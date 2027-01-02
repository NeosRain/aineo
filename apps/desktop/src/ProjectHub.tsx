import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  Board20Regular,
  Box20Regular,
  ChevronRight16Regular,
  Folder20Regular,
  Phone20Regular,
} from "@fluentui/react-icons";
import { poll } from "./poll";
import { Icon, type Action } from "./Detail";
import type { AppView } from "./model/apps";
import type { Progress } from "./model/messages";
import {
  kinds,
  linkedResources,
  projectGoal,
  projectProgress,
  stages,
  status,
  type Board,
  type Project,
  type Resource,
  type Stage,
  type Ticket,
} from "./model/projects";
import { ProjectForm, ResourceForm } from "./ProjectForms";
import { useTools } from "./useTools";
import { SkillCheck } from "./SkillCheck";
import { ProjectGit } from "./ProjectGit";
import { ProjectStart } from "./ProjectStart";
import { ExperienceLibrary } from "./Experience";
import "./projects.css";

type Page = "home" | "projects" | "resources";
type Props = {
  page: Page;
  focus: string;
  apps: AppView[];
  act: Action;
  busy: Record<string, string>;
  error: string;
  notify: (s: string) => void;
  navigate: (target: Page | "library" | "messages" | "android", focus?: string) => void;
};
export type Hub = Props & {
  board: Board;
  progress: Progress[];
  saving: boolean;
  edit: (change: Record<string, unknown>, revision?: number) => Promise<Board | undefined>;
  device: (operation: "borrow_device" | "release_device", args: Record<string, string>) => Promise<void>;
};

export function ProjectHub(props: Props) {
  const [board, setBoard] = useState<Board>();
  const [progress, setProgress] = useState<Progress[]>([]);
  const [failure, setFailure] = useState("");
  const [progressError, setProgressError] = useState("");
  const [saving, setSaving] = useState(false);
  const writing = useRef(false);
  function adopt(next: Board) {
    setBoard((old) => (old && old.revision >= next.revision ? old : next));
  }
  useEffect(() => {
    let active = true;
    const stop = poll(async () => {
      const [data, reports] = await Promise.allSettled([
        invoke<Board>("project_board"),
        invoke<Progress[]>("project_progress"),
      ]);
      if (!active) return;
      if (data.status === "fulfilled") {
        adopt(data.value);
        setFailure("");
      } else setFailure(String(data.reason));
      if (reports.status === "fulfilled") {
        setProgress(reports.value);
        setProgressError("");
      } else {
        setProgress([]);
        setProgressError(String(reports.reason));
      }
      return 3000;
    });
    return () => {
      active = false;
      stop();
    };
  }, []);
  async function write(operation: () => Promise<Board>) {
    if (writing.current) return;
    writing.current = true;
    setSaving(true);
    try {
      const result = await operation();
      adopt(result);
      return result;
    } catch (e) {
      props.notify(String(e));
    } finally {
      writing.current = false;
      setSaving(false);
    }
  }
  const edit: Hub["edit"] = (change, revision = board?.revision) =>
    write(() => invoke("edit_projects", { change, revision }));
  const device: Hub["device"] = async (operation, args) => {
    await write(async () => {
      await invoke(operation, args);
      return invoke("project_board");
    });
  };
  const hub = board && { ...props, board, progress, saving, edit, device };
  return (
    <div className="ph ph-stack">
      {[failure, progressError, props.error].filter(Boolean).map((e, i) => (
        <p role="alert" key={i}>
          {e}
        </p>
      ))}
      {!hub ? (
        !failure && <p>读取项目中…</p>
      ) : props.page === "home" ? (
        <HomePage hub={hub} />
      ) : props.page === "projects" ? (
        <Projects hub={hub} />
      ) : props.focus.startsWith("experience:") ? (
        <ExperienceLibrary key={props.focus} hub={hub} />
      ) : (
        <Resources hub={hub} />
      )}
    </div>
  );
}

function Meter({ p }: { p: Project }) {
  return (
    <span className="ph-meter">
      <progress value={p.completed} max={p.steps.length} aria-label={p.name + " 已完成步骤"} />
      {p.completed}/{p.steps.length}
    </span>
  );
}

function State({ hub, p }: { hub: Hub; p: Project }) {
  const text = status(p, hub.board.queue, projectProgress(p, hub.progress));
  return (
    <span className={"ph-status" + (["有阻塞", "脚本失败", "AI 遇阻"].includes(text) ? " problem" : "")}>
      {text}
    </span>
  );
}

const homeLimit = 6;
function homeProjects({ board, progress }: Hub) {
  const active = board.projects.filter((p) => p.stage === "active");
  const projects = [...active, ...board.projects.filter((p) => p.stage === "later")];
  const blocked = active.find((p) => p.blocker || projectProgress(p, progress)?.status === "failed");
  const priority = blocked?.id ?? board.queue[0]?.project;
  const index = projects.findIndex((p) => p.id === priority);
  if (index > 0) projects.unshift(...projects.splice(index, 1));
  return projects;
}

type Commits = Record<string, string>;

function HomePage({ hub }: { hub: Hub }) {
  const [commits, setCommits] = useState<Commits>({});
  const [failure, setFailure] = useState("");
  const ids = homeProjects(hub)
    .slice(0, homeLimit)
    .map((p) => p.id)
    .join(",");
  useEffect(() => {
    if (!ids) return;
    let live = true;
    const stop = poll(async () => {
      try {
        const rows = await invoke<Record<string, { summary?: string; error?: string }>>("project_commits", {
          ids: ids.split(","),
        });
        if (live) {
          const summaries: Commits = {};
          for (const [id, row] of Object.entries(rows)) {
            if (row.error) summaries[id] = "读取失败 · " + row.error;
            else if (row.summary) summaries[id] = "提交 · " + row.summary;
          }
          setCommits(summaries);
          setFailure("");
        }
      } catch (e) {
        if (live) setFailure(String(e));
      }
      return 60000;
    });
    return () => {
      live = false;
      stop();
    };
  }, [ids]);
  return (
    <>
      {failure && <small role="alert">{failure}</small>}
      <Home hub={hub} commits={commits} />
    </>
  );
}

export function Home({ hub, commits }: { hub: Hub; commits: Commits }) {
  const { apps, board, navigate } = hub;
  const projects = homeProjects(hub);
  const active = projects.filter((p) => p.stage === "active");
  const first = board.queue[0];
  const [selection, setSelection] = useState(projects[0]?.id);
  const visible = projects.slice(0, homeLimit);
  const current = visible.find((p) => p.id === selection) ?? visible[0];
  const report = current && projectProgress(current, hub.progress);
  const resources = current ? linkedResources(board.projects, current) : [];
  const linked = new Set(active.flatMap((p) => linkedResources(board.projects, p)));
  const priority = new Set(
    board.resources.filter((r) => r.kind === "software" && linked.has(r.id)).map((r) => r.target),
  );
  const quick = [...apps]
    .sort(
      (a, b) =>
        Number(priority.has(b.id)) - Number(priority.has(a.id)) || Number(b.running) - Number(a.running),
    )
    .slice(0, 4);
  return (
    <>
      <div className="ph-row">
        <h1>首页</h1>
        <button className="ph-link" onClick={() => navigate("messages")}>
          消息中心 <ChevronRight16Regular />
        </button>
      </div>
      {!current ? (
        <section className="ph-hero">
          <div className="ph-stack">
            <h2>{board.projects.length ? "本轮项目都已收好" : "从一个项目开始"}</h2>
            <p>添加已有工程，或新建一个项目。之后在这里看进度、给 AI 安排下一步。</p>
            <div className="ph-row">
              <button className="primary" onClick={() => navigate("projects", "new")}>
                添加项目
              </button>
              <button onClick={() => navigate("projects")}>全部项目</button>
              <button className="ph-link" onClick={() => navigate("resources")}>
                元工具中心
              </button>
            </div>
          </div>
          <div className="ph-art" aria-hidden>
            <span />
            <span />
            <span>
              <Board20Regular />
            </span>
          </div>
        </section>
      ) : (
        <div className="ph-work">
          <section className="ph-pick">
            <div className="ph-row">
              <h2>选个项目</h2>
              <button className="ph-link" onClick={() => navigate("projects")}>
                全部项目 <ChevronRight16Regular />
              </button>
            </div>
            {visible.map((p) => {
              const latest = projectProgress(p, hub.progress);
              const text =
                p.blocker || latest?.text || commits[p.id] || projectGoal(p) || "还没有进度，选中后可以问 AI";
              return (
                <button
                  key={p.id}
                  className="ph-choice"
                  aria-pressed={current.id === p.id}
                  onClick={() => setSelection(p.id)}
                >
                  <span className="ph-row">
                    <strong>
                      <Folder20Regular /> {p.name}
                    </strong>
                    <State p={p} hub={hub} />
                  </span>
                  <small title={text}>{text}</small>
                </button>
              );
            })}
            {projects.length > homeLimit && (
              <button className="ph-link" onClick={() => navigate("projects")}>
                还有 {projects.length - homeLimit} 个项目
              </button>
            )}
          </section>
          <section className="ph-hero ph-launch">
            <div className="ph-row">
              <h2>{current.name}</h2>
              <button className="ph-link" onClick={() => navigate("projects", current.id)}>
                项目详情 <ChevronRight16Regular />
              </button>
            </div>
            {commits[current.id] && <p title={commits[current.id]}>{commits[current.id]}</p>}
            {current.blocker && <p role="alert">卡在 · {current.blocker}</p>}
            {report && (
              <p className={report.status === "failed" ? "problem" : ""} title={report.text}>
                {new Date(report.updated).toLocaleString()} · {report.text}
              </p>
            )}
            <div className="ph-row">
              <small className="ph-grow">下一步 · {current.steps[current.completed]}</small>
              <Meter p={current} />
            </div>
            {!!resources.length && (
              <small>
                可复用 ·{" "}
                {board.resources
                  .filter((r) => resources.includes(r.id))
                  .map((r) => r.name)
                  .join("、")}
              </small>
            )}
            <ProjectStart hub={hub} p={current} key={current.id} />
          </section>
        </div>
      )}
      {first && (
        <div className="ph-row">
          <Phone20Regular />
          <span>
            {board.projects.find((p) => p.id === first.project)?.name} 正在使用{" "}
            {board.resources.find((r) => r.id === first.resource)?.name} · {board.queue.length - 1} 项排队
          </span>
          <button className="ph-link" onClick={() => navigate("resources", first.resource)}>
            设备队列 <ChevronRight16Regular />
          </button>
        </div>
      )}
      <div className="ph-row">
        <h2>常用软件</h2>
        <button className="ph-link" onClick={() => navigate("library")}>
          我的软件 <ChevronRight16Regular />
        </button>
      </div>
      {!quick.length && <small>从「我的软件」登记本机程序，项目常用的软件优先显示。</small>}
      <div className="ph-quick">
        {quick.map((a) => (
          <button
            className="ph-tile"
            key={a.id}
            disabled={!!hub.busy[a.id]}
            onClick={() => (a.running ? navigate("library", a.id) : hub.act(a, "launch"))}
          >
            <Icon app={a} />
            <span>
              {a.name}
              <small>{a.running ? "运行中" : "点击启动"}</small>
            </span>
          </button>
        ))}
      </div>
      {current && (
        <div className="ph-row">
          <button className="ph-link" onClick={() => navigate("projects", "new")}>
            ＋ 添加项目
          </button>
          <button className="ph-link" onClick={() => navigate("resources")}>
            元工具中心 <ChevronRight16Regular />
          </button>
        </div>
      )}
    </>
  );
}

function Projects({ hub }: { hub: Hub }) {
  const { focus, board, navigate, edit, saving } = hub;
  const [tab, setTab] = useState(focus === "map" ? "关系画板" : "看板");
  const [form, setForm] = useState(focus === "new" || focus.startsWith("use:"));
  const [selected, setSelected] = useState(focus);
  const [idea, setIdea] = useState<Board["ideas"][number]>();
  const p = board.projects.find((p) => p.id === selected && p.stage !== "archived");
  const open = (id: string) => setSelected(id);
  const move = (project: string, stage: Stage) => edit({ action: "move", project, stage });
  if (form)
    return (
      <ProjectForm
        hub={hub}
        project={p}
        idea={idea}
        close={() => {
          setForm(false);
          setIdea(undefined);
        }}
        seed={focus.startsWith("use:") ? focus.slice(4) : undefined}
      />
    );
  if (p) return <ProjectDetail key={p.id} hub={hub} p={p} back={() => open("")} change={() => setForm(true)} />;
  const archived = board.projects.filter((p) => p.stage === "archived");
  return (
    <>
      <div className="ph-row">
        <h1>我的项目</h1>
        <button className="primary" onClick={() => setForm(true)}>
          ＋ 添加项目
        </button>
      </div>
      <div className="ph-row">
        {["看板", "Git", "关系画板", "想法", "归档与合并"].map((label) => (
          <button key={label} aria-pressed={tab === label} onClick={() => setTab(label)}>
            {label}
          </button>
        ))}
        {tab === "看板" && (
          <label className="ph-check ph-end">
            同时推进
            <select
              value={board.limit}
              disabled={saving}
              onChange={(e) => edit({ action: "limit", limit: Number(e.target.value) })}
            >
              {[...new Set([1, 2, 3, 4, 5, 6, 8, 10, board.limit])].map((n) => (
                <option key={n}>{n}</option>
              ))}
            </select>
          </label>
        )}
      </div>
      {tab === "Git" ? (
        <ProjectGit open={open} />
      ) : tab === "想法" ? (
        <Ideas
          hub={hub}
          create={(item) => {
            setIdea(item);
            setForm(true);
          }}
        />
      ) : tab === "关系画板" ? (
        <Relations hub={hub} open={open} />
      ) : tab === "归档与合并" ? (
        <>
          {!archived.length && <small>这里会保留归档的项目与合并记录。</small>}
          {archived.map((q) => (
            <div key={q.id} className="ph-box ph-row">
              <strong className="ph-grow">
                {q.name}
                {q.parent ? " → " + board.projects.find((p) => p.id === q.parent)?.name : ""}
              </strong>
              <button disabled={saving} onClick={() => move(q.id, "later")}>
                {q.parent ? "撤销合并" : "恢复"}
              </button>
              {!q.parent && (
                <details>
                  <summary>移除</summary>
                  <button disabled={saving} onClick={() => edit({ action: "remove", project: q.id })}>
                    确认移除登记，保留文件
                  </button>
                </details>
              )}
            </div>
          ))}
        </>
      ) : (
        <>
          <div className="ph-columns">
            {(["active", "later", "done"] as const).map((stage) => {
              const items = board.projects.filter((p) => p.stage === stage);
              return (
                <section
                  className="ph-lane ph-stack"
                  key={stage}
                  onDragOver={(e) => e.preventDefault()}
                  onDrop={(e) => {
                    e.preventDefault();
                    const id = e.dataTransfer.getData("application/neoflow-project");
                    if (board.projects.some((q) => q.id === id)) void move(id, stage);
                  }}
                >
                  <div className="ph-row">
                    <strong>{stages[stage]}</strong>
                    <small className="ph-end">
                      {items.length}
                      {stage === "active" ? " / " + board.limit : ""}
                    </small>
                  </div>
                  {items.map((q) => (
                    <button
                      key={q.id}
                      draggable
                      onDragStart={(e) => e.dataTransfer.setData("application/neoflow-project", q.id)}
                      className="ph-tile ph-project"
                      onClick={() => open(q.id)}
                    >
                      <strong>
                        <Folder20Regular /> {q.name}
                      </strong>
                      <span>{projectGoal(q) || "点击设置目标或查进度"}</span>
                      <Meter p={q} />
                      <span className="ph-row">
                        <small>{q.agent || q.steps[q.completed]}</small>
                        <State p={q} hub={hub} />
                      </span>
                    </button>
                  ))}
                </section>
              );
            })}
          </div>
          <div className="ph-row">
            <small>点开项目可调整排期、步骤和关联资源。</small>
            <button className="ph-link ph-end" onClick={() => navigate("resources")}>
              管理共用资源
            </button>
          </div>
        </>
      )}
    </>
  );
}

function Ideas({ hub, create }: { hub: Hub; create: (item: Board["ideas"][number]) => void }) {
  const [text, setText] = useState("");
  const available = hub.board.projects.filter((p) => p.stage !== "archived");
  return (
    <>
      <form
        className="ph-row"
        onSubmit={async (e) => {
          e.preventDefault();
          if (await hub.edit({ action: "note", text: text.trim() })) setText("");
        }}
      >
        <input
          className="ph-grow"
          required
          maxLength={200}
          placeholder="先记一句话，想清楚再立项"
          aria-label="想法"
          value={text}
          onChange={(e) => setText(e.target.value)}
        />
        <button className="primary" disabled={hub.saving}>
          记下来
        </button>
      </form>
      {hub.board.ideas.map((item) => (
        <form
          key={item.id}
          className="ph-row ph-box"
          onSubmit={(e) => {
            e.preventDefault();
            void hub.edit({
              action: "attach",
              idea: item.id,
              project: new FormData(e.currentTarget).get("project"),
            });
          }}
        >
          <strong className="ph-grow">{item.text}</strong>
          {available.length > 0 && (
            <>
              <select name="project" aria-label="并入哪个项目" required defaultValue="">
                <option value="" disabled>
                  选择项目
                </option>
                {available.map((p) => (
                  <option key={p.id} value={p.id}>
                    {p.name}
                  </option>
                ))}
              </select>
              <button disabled={hub.saving}>并入待办</button>
            </>
          )}
          <button type="button" onClick={() => create(item)}>
            单独立项
          </button>
          <button
            type="button"
            className="ph-link"
            disabled={hub.saving}
            onClick={() => hub.edit({ action: "discard", idea: item.id })}
          >
            移除
          </button>
        </form>
      ))}
    </>
  );
}

function ProjectDetail({
  hub,
  p,
  back,
  change,
}: {
  hub: Hub;
  p: Project;
  back: () => void;
  change: () => void;
}) {
  const { board, edit, navigate, saving, notify } = hub;
  const report = projectProgress(p, hub.progress);
  const links = linkedResources(board.projects, p);
  const targets = board.projects.filter((q) => q.id !== p.id && q.stage !== "archived");
  const children = board.projects.filter((q) => q.parent === p.id);
  const [into, setInto] = useState("");
  return (
    <>
      <div className="ph-row">
        <button className="ph-link" onClick={back}>
          ‹ 返回
        </button>
        <h1>{p.name}</h1>
        <button onClick={() => navigate("android", p.id)}>
          <Phone20Regular />
          安卓工作台
        </button>
        <button className="ph-end" onClick={change}>
          编辑项目
        </button>
      </div>
      <section className="ph-box ph-stack">
        <div className="ph-row">
          <h2>{projectGoal(p) || "安排下一步"}</h2>
          <State p={p} hub={hub} />
          <select
            className="ph-end"
            aria-label="安排阶段"
            disabled={saving}
            value={p.stage}
            onChange={(e) => edit({ action: "move", project: p.id, stage: e.target.value })}
          >
            {Object.entries(stages).map(([id, name]) => (
              <option key={id} value={id}>
                {name}
              </option>
            ))}
          </select>
          <button disabled={saving} onClick={() => edit({ action: "move", project: p.id, stage: p.stage })}>
            置顶
          </button>
        </div>
        {p.blocker && <p role="alert">阻塞 · {p.blocker}</p>}
        <div className="ph-row">
          <Meter p={p} />
          <strong className="ph-grow">{p.steps[p.completed] ?? "已完成"}</strong>
          {p.stage === "later" && (
            <button disabled={saving} onClick={() => edit({ action: "move", project: p.id, stage: "active" })}>
              开始推进
            </button>
          )}
          {p.stage === "active" && (
            <button
              className="primary"
              disabled={saving || !!p.blocker}
              onClick={() => edit({ action: "advance", project: p.id, step: p.completed })}
            >
              完成这一步
            </button>
          )}
        </div>
        {p.stage !== "done" && <ProjectStart hub={hub} p={p} />}
        <details>
          <summary>工作流与交接 · {p.agent || "未指定"}</summary>
          <ol>
            {p.steps.map((s, i) => (
              <li key={i}>
                {i < p.completed ? "✓ " : i === p.completed ? "当前 · " : ""}
                {s}
              </li>
            ))}
          </ol>
          <code>neoflow project brief {p.id}</code>
        </details>
        {p.acceptance && p.acceptance !== p.goal && <p>完成条件　{p.acceptance}</p>}
        {p.later && <p>以后再做　{p.later}</p>}
        {children.map((q) => (
          <div className="ph-row" key={q.id}>
            已并入 · {q.name}　{q.goal}
            <button disabled={saving} onClick={() => edit({ action: "move", stage: "later", project: q.id })}>
              撤销合并
            </button>
          </div>
        ))}
        <div className="ph-row">
          <small className="ph-grow">{p.path}</small>
          <button onClick={() => invoke("open_project", { id: p.id }).catch((e) => notify(String(e)))}>
            打开目录
          </button>
        </div>
      </section>
      <ProjectGit project={p.id} />
      <section className="ph-box ph-stack">
        <div className="ph-row">
          <h2>共用资源</h2>
          <button onClick={() => navigate("resources", "experience:" + p.id)}>功能经验</button>
          <button className="ph-link" onClick={() => navigate("resources")}>
            元工具中心
          </button>
        </div>
        {board.resources.some((r) => r.kind === "skill" && p.resources.includes(r.id)) && (
          <SkillCheck key={board.revision} revision={board.revision} project={p.id} />
        )}
        {!links.length && <small>在「编辑项目」里选择已有的 Skill、设备与工具。</small>}
        {board.resources
          .filter((r) => links.includes(r.id))
          .map((r) => (
            <div key={r.id} className="ph-row">
              <button onClick={() => navigate("resources", r.id)}>{r.name}</button>
              <small>{kinds[r.kind]}</small>
              {r.kind === "device" && <Borrow hub={hub} project={p} resource={r} />}
              {r.kind === "software" && <button onClick={() => navigate("library", r.target)}>软件详情</button>}
            </div>
          ))}
      </section>
      <section className="ph-box ph-stack">
        <div className="ph-row">
          <h2>脚本进度</h2>
          <button className="ph-link" onClick={() => navigate("messages")}>
            消息中心
          </button>
        </div>
        {report ? (
          <>
            <small>
              {report.job} · {new Date(report.updated).toLocaleString()} ·{" "}
              {{ running: "运行中", failed: "失败", done: "完成", cancelled: "已取消" }[report.status]}
            </small>
            <p>{report.text}</p>
          </>
        ) : (
          <small>上报时将项目名设为「{p.name}」。</small>
        )}
      </section>
      {!children.length && !!targets.length && (
        <details>
          <summary>合并到其他项目</summary>
          <div className="ph-row">
            <select aria-label="目标项目" value={into} onChange={(e) => setInto(e.target.value)}>
              <option value="">选择目标项目</option>
              {targets.map((q) => (
                <option key={q.id} value={q.id}>
                  {q.name}
                </option>
              ))}
            </select>
            <button disabled={saving || !into} onClick={() => edit({ action: "merge", project: p.id, into })}>
              合并目标和资源引用
            </button>
            <small>保留两个目录，可撤销。</small>
          </div>
        </details>
      )}
    </>
  );
}

function Relations({ hub, open }: { hub: Hub; open: (id: string) => void }) {
  const { board, navigate } = hub;
  const projects = board.projects.filter((p) => p.stage !== "archived");
  const resources = board.resources;
  const [focus, setFocus] = useState("");
  const links = projects.flatMap((p, i) =>
    linkedResources(board.projects, p).map((id) => ({
      p: p.id,
      r: id,
      y: ((i + 0.5) / projects.length) * 100,
      z: ((resources.findIndex((r) => r.id === id) + 0.5) / resources.length) * 100,
    })),
  );
  const active = focus || projects[0]?.id;
  const p = projects.find((q) => q.id === active);
  const r = resources.find((q) => q.id === active);
  const selected = links.filter((l) => l.p === active || l.r === active);
  const height = Math.max(projects.length, resources.length) * 62;
  return (
    <>
      <div className="ph-graph" style={{ minHeight: height }}>
        <div>
          {projects.map((q) => (
            <button
              key={q.id}
              aria-pressed={active === q.id}
              className={selected.some((l) => l.p === q.id) ? "linked" : ""}
              onClick={() => setFocus(q.id)}
            >
              {q.name}
            </button>
          ))}
        </div>
        <svg width="100%" height="100%" preserveAspectRatio="none" viewBox="0 0 100 100" aria-hidden>
          {[...links.filter((l) => !selected.includes(l)), ...selected].map((l) => (
            <path
              key={l.p + l.r}
              d={"M0 " + l.y + " C52 " + l.y + " 48 " + l.z + " 100 " + l.z}
              fill="none"
              vectorEffect="non-scaling-stroke"
              stroke={selected.includes(l) ? "var(--acc)" : "var(--line2)"}
              strokeWidth="2"
            />
          ))}
        </svg>
        <div>
          {resources.map((q) => (
            <button
              key={q.id}
              aria-pressed={active === q.id}
              className={selected.some((l) => l.r === q.id) ? "linked" : ""}
              onClick={() => setFocus(q.id)}
            >
              {q.name}
            </button>
          ))}
        </div>
      </div>
      <div className="ph-row">
        <small>选中项目或资源，查看共用关系 · {selected.length} 条</small>
        {p && <button onClick={() => open(p.id)}>进入项目</button>}
        <button onClick={() => navigate("resources", r?.id)}>{r ? "资源详情" : "元工具中心"}</button>
      </div>
    </>
  );
}

function Borrow({ hub, project, resource }: { hub: Hub; project: Project; resource: Resource }) {
  const { queue } = hub.board;
  const position = queue.findIndex((t) => t.project === project.id && t.resource === resource.id);
  if (position >= 0)
    return (
      <button className="ph-link" onClick={() => hub.navigate("resources", resource.id)}>
        {position === 0 ? "使用中 · 查看队列" : "排队第 " + position + " 位"}
      </button>
    );
  return (
    project.stage !== "done" && (
      <button
        disabled={hub.saving}
        onClick={() => hub.device("borrow_device", { project: project.id, resource: resource.id })}
      >
        {queue.length ? "加入队列" : "借用设备"}
      </button>
    )
  );
}

function QueueRow({ hub, item, index }: { hub: Hub; item: Ticket; index: number }) {
  const [confirm, setConfirm] = useState(false);
  const { projects, resources } = hub.board;
  return (
    <div className="ph-row">
      <strong>{index ? "等待 " + index : "使用中"}</strong>
      <span className="ph-grow">
        {projects.find((p) => p.id === item.project)?.name} ·{" "}
        {resources.find((r) => r.id === item.resource)?.name}
        <small>
          {item.owner} · {item.ticket}
        </small>
      </span>
      {!confirm ? (
        <button onClick={() => setConfirm(true)}>{index ? "取消排队" : "归还设备"}</button>
      ) : (
        <>
          <button
            className="primary"
            disabled={hub.saving}
            onClick={() => hub.device("release_device", { ticket: item.ticket, owner: item.owner })}
          >
            {index ? "确认取消" : "已结束并清理，确认归还"}
          </button>
          <button onClick={() => setConfirm(false)}>返回</button>
        </>
      )}
    </div>
  );
}

function Resources({ hub }: { hub: Hub }) {
  const { board, navigate, edit, saving, focus } = hub;
  const [form, setForm] = useState(false);
  const [filter, setFilter] = useState("");
  const [selected, setSelected] = useState(focus);
  const { tools, found, loading, skills, scan, warnings } = useTools(board);
  const [query, setQuery] = useState("");
  const r = tools.find((item) => item.id === selected);
  const skill = skills.find((item) => r?.target === "builtin:" + item.key);
  const registered = board.resources.some((item) => item.id === selected);
  const items = tools.filter(
    (o) =>
      (!filter ||
        (filter === "adaptive"
          ? o.target.startsWith("builtin:") && o.target !== "builtin:starter"
          : o.kind === filter)) &&
      o.name.toLowerCase().includes(query.trim().toLowerCase()),
  );
  const related = (id: string) =>
    board.projects.filter((p) => p.stage !== "archived" && linkedResources(board.projects, p).includes(id));
  if (form)
    return (
      <ResourceForm
        hub={hub}
        close={() => {
          setForm(false);
          setFilter("");
        }}
      />
    );
  return (
    <>
      <div className="ph-row">
        <h1>元工具中心</h1>
        <button onClick={() => navigate("resources", "experience:")}>功能经验库</button>
        {r ? (
          <button onClick={() => setSelected("")}>全部资源</button>
        ) : (
          <>
            <button disabled={loading} onClick={scan}>
              {loading ? "发现中…" : "重新扫描"}
            </button>
            <button className="primary" onClick={() => setForm(true)}>
              ＋ 登记资源
            </button>
          </>
        )}
      </div>
      {!r && (
        <div className="ph-row">
          <input
            className="ph-grow"
            aria-label="搜索元工具"
            placeholder="搜技能、设备、组件…"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
          />
          <small>
            已登记 {board.resources.length} · 本机发现{" "}
            {found.filter((o) => !o.target.startsWith("builtin:")).length} · 内置 {skills.length}
          </small>
        </div>
      )}
      {warnings.length > 0 && (
        <details>
          <summary>部分目录无法扫描 · {warnings.length}</summary>
          {warnings.map((v, i) => (
            <p key={i}>{v}</p>
          ))}
        </details>
      )}
      {r && (
        <section className="ph-box ph-stack">
          <div className="ph-row">
            <Box20Regular />
            <h2>{r.name}</h2>
            <small>
              {kinds[r.kind]} · {r.id}
            </small>
            <button className="ph-end" onClick={() => navigate("projects", "use:" + r.id)}>
              用于新项目
            </button>
          </div>
          {skill ? (
            <>
              <p>{skill.guide}</p>
              <small>参考资料 · {skill.source}</small>
            </>
          ) : (
            <p>{r.target}</p>
          )}
          {!registered && <small>用于新项目时自动登记，以后可直接复用。</small>}
          {r.kind === "software" && hub.apps.some((a) => a.id === r.target) && (
            <div>
              <button onClick={() => navigate("library", r.target)}>打开软件详情</button>
            </div>
          )}
          {registered && (
            <details>
              <summary>管理引用</summary>
              <button disabled={saving} onClick={() => edit({ action: "forget", resource: r.id })}>
                移除登记，保留原件
              </button>
            </details>
          )}
        </section>
      )}
      {(!r || r.kind === "device") && (board.queue.length > 0 || r) && (
        <section className="ph-box ph-stack">
          <div className="ph-row">
            <h2>设备队列</h2>
            <small>本机共用 1 个名额 · 使用方确认归还</small>
          </div>
          {!board.queue.length && <small>空闲。仅分配使用权，借用后连接已有设备。</small>}
          {board.queue.map((t, i) => (
            <QueueRow key={t.ticket + ":" + i} hub={hub} item={t} index={i} />
          ))}
        </section>
      )}
      {r ? (
        <>
          <h2>关联项目</h2>
          {related(r.id).map((p) => (
            <div className="ph-row ph-box" key={p.id}>
              <button className="ph-link" onClick={() => navigate("projects", p.id)}>
                {p.name}
              </button>
              {r.kind === "device" && <Borrow hub={hub} project={p} resource={r} />}
            </div>
          ))}
          {!related(r.id).length && <small>在项目详情中点「编辑项目」即可关联。</small>}
        </>
      ) : (
        <>
          <div className="ph-row">
            <button aria-pressed={!filter} onClick={() => setFilter("")}>
              全部
            </button>
            <button aria-pressed={filter === "adaptive"} onClick={() => setFilter("adaptive")}>
              多端适配
            </button>
            {Object.entries(kinds).map(([k, title]) => (
              <button aria-pressed={filter === k} key={k} onClick={() => setFilter(k)}>
                {title}
              </button>
            ))}
          </div>
          <div className="ph-tools">
            {items.map((o) => (
              <button className="ph-tile" title={o.target} key={o.id} onClick={() => setSelected(o.id)}>
                {o.kind === "device" ? <Phone20Regular /> : <Box20Regular />}
                <span className="ph-grow">
                  {o.name}
                  <small>
                    {kinds[o.kind]} · {o.target.startsWith("builtin:") ? "内置" : o.target}
                  </small>
                </span>
                <small>{found.includes(o) ? "查看" : related(o.id).length + " 个项目"}</small>
                <ChevronRight16Regular />
              </button>
            ))}
          </div>
          {!loading && !items.length && <p className="ph-box">没有匹配的元工具，可手动登记。</p>}
          <h2>我的流程模板</h2>
          {!board.templates.length && <small>在添加项目时展开「调整工作流」保存模板。</small>}
          {board.templates.map((t) => (
            <details key={t.name} className="ph-box">
              <summary>
                {t.name} · {t.steps.length} 步
              </summary>
              <p>{t.steps.join(" → ")}</p>
              <p>{t.resources.map((id) => board.resources.find((r) => r.id === id)?.name).join(" · ")}</p>
              <button disabled={saving} onClick={() => edit({ action: "delete_template", name: t.name })}>
                移除模板
              </button>
            </details>
          ))}
        </>
      )}
    </>
  );
}
