import { useEffect, useRef, useState, type FormEvent } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { Project } from "./model/projects";
import type { Hub } from "./ProjectHub";
import "./experience.css";

type Draft = {
  project: string;
  title: string;
  summary: string;
  keywords: string;
  exclude: string;
  source: string;
  symbol: string;
  tools: string;
  verification: string;
  notes: string;
  history: string;
  agent: string;
};
type Item = Draft & {
  id: string;
  name: string;
  created: string;
  approved: boolean;
  status: string;
  pictures: string[];
  version: { digest: string; commit: string; modified: boolean; checkpoint: string };
  reuse: { project: string; name: string; time: string; adopted: boolean; note: string }[];
};
type Detail = { item: Item; pictures: string[]; imageError?: string; trace: string };

type EditorProps = {
  projects: Project[];
  project?: string;
  original?: Item;
  notes?: string;
  pictures?: string[];
  close: () => void;
  saved: (item: Item) => void;
};

export function ExperienceEditor({
  projects,
  project,
  original,
  notes,
  pictures = [],
  close,
  saved,
}: EditorProps) {
  const ref = useRef<HTMLDialogElement>(null);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState("");
  useEffect(() => {
    const dialog = ref.current!;
    dialog.showModal();
    return () => dialog.close();
  }, []);
  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (saving) return;
    const draft = Object.fromEntries(new FormData(event.currentTarget));
    setSaving(true);
    try {
      saved(await invoke<Item>("experience_save", { draft, pictures }));
    } catch (e) {
      setError(String(e));
      setSaving(false);
    }
  }
  return (
    <dialog
      className="ex-edit"
      ref={ref}
      aria-label="收录功能"
      onCancel={(event) => {
        event.preventDefault();
        if (!saving) close();
      }}
    >
      <form className="ph-stack" onSubmit={submit}>
        <div className="ph-row">
          <h2>{original ? "另存功能版本" : "收录功能"}</h2>
          <small>仅保存在本机</small>
        </div>
        <div className="ex-columns">
          <label>
            来源项目
            <select name="project" required defaultValue={project || original?.project || ""}>
              <option value="">选择项目</option>
              {projects.map((p) => (
                <option value={p.id} key={p.id}>
                  {p.name}
                </option>
              ))}
            </select>
          </label>
          <label>
            功能名称
            <input
              required
              name="title"
              maxLength={100}
              placeholder="例如  ·  顶部状态胶囊"
              defaultValue={original?.title}
            />
          </label>
        </div>
        <label>
          解决什么问题
          <textarea
            required
            name="summary"
            rows={2}
            placeholder="描述效果、交互和适用场景，供其他项目检索"
            defaultValue={original?.summary}
          />
        </label>
        <div className="ex-columns">
          <label>
            检索词
            <input name="keywords" placeholder="用空格分隔" defaultValue={original?.keywords} />
          </label>
          <label>
            排除词
            <input name="exclude" placeholder="例如  ·  静态按钮" defaultValue={original?.exclude} />
          </label>
          <label>
            源码相对路径
            <input name="source" placeholder="如 src/View.kt" defaultValue={original?.source} />
          </label>
          <label>
            类或函数
            <input name="symbol" defaultValue={original?.symbol} />
          </label>
          <label>
            已用 Skill、库和环境
            <input name="tools" defaultValue={original?.tools} />
          </label>
          <label>
            开发 Agent
            <input name="agent" placeholder="如 Claude Code" defaultValue={original?.agent} />
          </label>
        </div>
        <label>
          验证结果
          <input
            name="verification"
            placeholder="命令、设备与实际结果"
            defaultValue={original?.verification}
          />
        </label>
        <label>
          设计取舍和批注
          <textarea name="notes" rows={2} defaultValue={notes ?? original?.notes} />
        </label>
        <label>
          历史线索
          <input name="history" placeholder="会话编号、检查点或文档位置" defaultValue={original?.history} />
        </label>
        {pictures.length > 0 && <small>将随记录保存 {pictures.length} 张冻结截图</small>}
        {error && <p role="alert">{error}</p>}
        <div className="ph-row">
          <button type="button" className="ph-end" disabled={saving} onClick={close}>
            取消
          </button>
          <button className="primary" disabled={saving}>
            {saving ? "保存中…" : "保存草稿"}
          </button>
        </div>
      </form>
    </dialog>
  );
}

function Evidence({
  detail,
  projects,
  changed,
  edit,
}: {
  detail: Detail;
  projects: Project[];
  changed: (v: Item) => void;
  edit: () => void;
}) {
  const { item, pictures, trace, imageError } = detail;
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  async function write(command: string, args: Record<string, unknown>) {
    setBusy(true);
    setError("");
    try {
      changed(await invoke<Item>(command, args));
      return true;
    } catch (e) {
      setError(String(e));
      return false;
    } finally {
      setBusy(false);
    }
  }
  async function reuse(e: FormEvent<HTMLFormElement>) {
    e.preventDefault();
    const form = e.currentTarget;
    const data = new FormData(form);
    const event = {
      id: item.id,
      project: data.get("project"),
      note: data.get("note"),
      adopted: data.get("outcome") === "yes",
    };
    if (await write("experience_record", { event })) form.reset();
  }
  const rows = [
    ["检索词", item.keywords],
    ["排除词", item.exclude],
    ["使用工具", item.tools],
    ["验证", item.verification || "未记录验证结果"],
    ["取舍", item.notes],
    ["开发 Agent", item.agent],
    ["历史线索", item.history],
    ["Entire", item.version.checkpoint],
  ];
  return (
    <section className="ph-box ph-stack ex-detail">
      <div className="ph-row">
        <h2>{item.title}</h2>
        <span className="ex-tag">{item.approved ? "已认可" : "草稿"}</span>
      </div>
      <small>
        {item.name} · {new Date(item.created).toLocaleString()} · {item.id}
      </small>
      <div className="ex-text">{item.summary}</div>
      <div className="ph-row">
        <button
          disabled={busy}
          aria-pressed={item.approved}
          onClick={() => write("experience_approve", { id: item.id, approved: !item.approved })}
        >
          {item.approved ? "撤销认可" : "认可此版本"}
        </button>
        <button disabled={busy} onClick={edit}>
          另存版本
        </button>
        <button
          disabled={busy}
          onClick={() =>
            navigator.clipboard.writeText("neoflow project experience get " + item.id).then(
              () => setError(""),
              (e) => setError(String(e)),
            )
          }
        >
          复制查询命令
        </button>
      </div>
      {pictures.length > 0 && (
        <div className="ex-columns">
          {pictures.map((png, i) => (
            <div key={i}>
              <small>{pictures.length === 1 ? "批注截图" : i === 0 ? "改前" : "改后"}</small>
              <img className="ex-image" alt={"截图 " + (i + 1)} src={"data:image/png;base64," + png} />
            </div>
          ))}
        </div>
      )}
      {imageError && <p role="alert">{imageError}</p>}
      <div className="ex-source">
        <strong>{item.status}</strong>
        {item.source && (
          <code>
            {item.source} {item.symbol}
          </code>
        )}
        {item.version.commit && <small>最近修改此文件的提交 · {item.version.commit}</small>}
        {item.version.modified && <small>采集的是工作区版本</small>}
        {item.version.digest && <small>SHA256 · {item.version.digest}</small>}
      </div>
      <dl>
        {rows
          .filter(([, value]) => value)
          .map(([key, value]) => (
            <div key={key}>
              <dt>{key}</dt>
              <dd>{value}</dd>
            </div>
          ))}
      </dl>
      <details>
        <summary>本地 Git 与 Entire 记录</summary>
        <pre>{trace || "暂无本地提交"}</pre>
      </details>
      <strong>复用记录 · {item.reuse.length}</strong>
      {item.reuse.map((entry, index) => (
        <div key={index}>
          <small>
            {entry.name} · {entry.adopted ? "已采用" : "未采用"} · {new Date(entry.time).toLocaleDateString()}
          </small>
          {entry.note}
        </div>
      ))}
      <form className="ph-stack" onSubmit={reuse}>
        <div className="ph-row">
          <select name="project" required aria-label="复用项目" defaultValue="">
            <option value="">目标项目</option>
            {projects.map((p) => (
              <option key={p.id} value={p.id}>
                {p.name}
              </option>
            ))}
          </select>
          <select name="outcome" aria-label="采用情况">
            <option value="yes">已采用</option>
            <option value="no">未采用</option>
          </select>
        </div>
        <div className="ph-row">
          <input className="ph-grow" name="note" required placeholder="适配结果或放弃原因" />
          <button disabled={busy}>记录结果</button>
        </div>
      </form>
      {error && <p role="alert">{error}</p>}
    </section>
  );
}

export function ExperienceLibrary({ hub }: { hub: Hub }) {
  const { board, focus, navigate, notify } = hub;
  const [project, setProject] = useState(focus.split(":")[1] || "");
  const [query, setQuery] = useState("");
  const [selected, select] = useState("");
  const [editing, edit] = useState<"new" | "copy">();
  const [items, setItems] = useState<Item[]>();
  const [detail, setDetail] = useState<Detail>();
  const [error, setError] = useState("");
  const [revision, reload] = useState(0);
  const projects = board.projects.filter((p) => p.stage !== "archived");
  useEffect(() => {
    let active = true;
    setError("");
    const timer = setTimeout(() => {
      invoke<Item[]>("experience_search", { query }).then(
        (rows) => {
          if (active) setItems(rows);
        },
        (e) => {
          if (active) setError(String(e));
        },
      );
    }, 130);
    return () => {
      active = false;
      clearTimeout(timer);
    };
  }, [query, revision]);
  const rows = items?.filter(
    (i) => !project || i.project === project || i.reuse.some((r) => r.project === project),
  );
  const id = rows?.find((i) => i.id === selected)?.id || rows?.[0]?.id;
  useEffect(() => {
    setDetail(undefined);
    if (!id) return;
    let active = true;
    invoke<Detail>("experience_detail", { id }).then(
      (v) => {
        if (active) setDetail(v);
      },
      (e) => {
        if (active) setError(String(e));
      },
    );
    return () => {
      active = false;
    };
  }, [id, revision]);
  return (
    <>
      <div className="ph-row">
        <button className="ph-link" onClick={() => navigate("resources")}>
          ‹ 元工具中心
        </button>
        <h1 className="ph-grow">功能经验库</h1>
        <button onClick={() => reload((v) => v + 1)}>刷新</button>
        <button className="primary" disabled={!projects.length} onClick={() => edit("new")}>
          ＋ 收录功能
        </button>
      </div>
      <div className="ph-row">
        <input
          className="ph-grow"
          type="search"
          placeholder="描述想要的效果，或搜索功能名称…"
          value={query}
          onChange={(e) => {
            setQuery(e.target.value);
            select("");
          }}
        />
        <select aria-label="筛选关联项目" value={project} onChange={(e) => setProject(e.target.value)}>
          <option value="">全部项目</option>
          {board.projects.map((p) => (
            <option key={p.id} value={p.id}>
              {p.name}
            </option>
          ))}
        </select>
      </div>
      {error && <p role="alert">{error}</p>}
      {rows && !rows.length && (
        <section className="ph-hero">
          <div>
            <h2>{query || project ? "没有匹配的功能" : "收录第一个可复用功能"}</h2>
            <p>
              {!projects.length
                ? "先在「我的项目」登记一个项目。"
                : query || project
                  ? "试试更具体的效果描述，或切换到全部项目。"
                  : "从源码或安卓工作台的对比画面开始，留下设计理由和验证结果。"}
            </p>
          </div>
        </section>
      )}
      {rows && rows.length > 0 && (
        <div className="ex-layout">
          <div className="ph-pick">
            <small>{rows.length} 条经验</small>
            {rows.map((i) => (
              <button
                className="ph-choice"
                key={i.id}
                aria-pressed={i.id === id}
                onClick={() => select(i.id)}
              >
                <strong>{i.title}</strong>
                <small>
                  {i.name} · {i.approved ? "已认可" : "草稿"} · {i.reuse.length} 条反馈
                </small>
              </button>
            ))}
          </div>
          {detail && detail.item.id === id && (
            <Evidence
              key={id}
              detail={detail}
              projects={projects}
              edit={() => edit("copy")}
              changed={(item) => {
                setDetail({ ...detail, item });
                setItems((old) => old?.map((i) => (i.id === item.id ? item : i)));
                notify("已更新功能经验");
              }}
            />
          )}
        </div>
      )}
      {editing && (
        <ExperienceEditor
          projects={projects}
          project={editing === "new" ? project : undefined}
          original={editing === "copy" ? detail?.item : undefined}
          pictures={editing === "copy" ? detail?.pictures : undefined}
          close={() => edit(undefined)}
          saved={(item) => {
            edit(undefined);
            setProject("");
            setQuery("");
            select(item.id);
            reload((v) => v + 1);
            notify("已保存到功能经验库");
          }}
        />
      )}
    </>
  );
}
