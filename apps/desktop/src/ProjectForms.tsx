import { useEffect, useState } from "react";
import { isTauri } from "@tauri-apps/api/core";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { kinds, type Idea, type Kind, type Project, type Template } from "./model/projects";
import { useTools } from "./useTools";
import { recommend } from "./model/tools";
import type { Hub } from "./ProjectHub";

function LocalPath({ value, label, change }: { value: string; label: string; change: (s: string) => void }) {
  useEffect(() => {
    if (!isTauri()) return;
    let active = true;
    const stop = getCurrentWebview().onDragDropEvent(({ payload }) => {
      if (
        active &&
        payload.type === "drop" &&
        payload.paths.length === 1 &&
        !payload.paths[0].toLowerCase().endsWith(".aineo-profile")
      )
        change(payload.paths[0]);
    });
    return () => {
      active = false;
      void stop.then((remove) => remove()).catch(console.error);
    };
  }, [change]);
  return (
    <label>
      {label}
      <input
        required
        placeholder="拖到窗口或粘贴绝对路径"
        value={value}
        onChange={(e) => change(e.target.value)}
      />
    </label>
  );
}

export function ResourceForm({ hub, close }: { hub: Hub; close: () => void }) {
  const [name, setName] = useState("");
  const [target, setTarget] = useState("");
  const [kind, setKind] = useState<Kind>("skill");
  const [revision] = useState(hub.board.revision);
  return (
    <form
      className="ph-box ph-stack"
      onSubmit={async (e) => {
        e.preventDefault();
        if (await hub.edit({ action: "resource", name: name.trim(), kind, target: target.trim() }, revision))
          close();
      }}
    >
      <h2>登记已有资源</h2>
      <div className="ph-pair">
        <label>
          类型
          <select
            value={kind}
            onChange={(e) => {
              setKind(e.target.value as Kind);
              setTarget("");
            }}
          >
            {Object.entries(kinds).map(([id, label]) => (
              <option key={id} value={id}>
                {label}
              </option>
            ))}
          </select>
        </label>
        <label>
          显示名称
          <input required maxLength={80} value={name} onChange={(e) => setName(e.target.value)} />
        </label>
      </div>
      {kind === "software" ? (
        <label>
          已登记的软件
          <select
            required
            value={target}
            onChange={(e) => {
              const id = e.target.value;
              setTarget(id);
              if (!name) setName(hub.apps.find((a) => a.id === id)?.name ?? "");
            }}
          >
            <option value="">选择软件</option>
            {hub.apps.map((a) => (
              <option key={a.id} value={a.id}>
                {a.name}
              </option>
            ))}
          </select>
        </label>
      ) : kind === "device" ? (
        <label>
          已有模拟器名称或设备序列号
          <input
            required
            value={target}
            placeholder="例如 Pixel_API_35"
            onChange={(e) => setTarget(e.target.value)}
          />
        </label>
      ) : (
        <LocalPath
          value={target}
          change={setTarget}
          label={kind === "skill" ? "SKILL.md 文件或所在目录" : "本地文件或目录"}
        />
      )}
      <small>
        {kind === "device"
          ? "按同一 NeoFlow 根目录排队。借用方负责连接设备和清理测试数据。"
          : "仅登记引用，多个项目共用一份。"}
      </small>
      <div className="ph-row">
        <button className="primary" disabled={hub.saving}>
          登记
        </button>
        <button type="button" onClick={close}>
          取消
        </button>
      </div>
    </form>
  );
}

const standard: Template = {
  name: "通用开发",
  steps: ["明确完成条件", "实现最小功能", "构建与测试", "验收和交接"],
  resources: [],
};
const android: Template = {
  name: "Android 开发",
  steps: [
    "明确完成条件",
    "核对 JDK 和 SDK",
    "接入组件",
    "实现功能",
    "构建与单测",
    "借用设备验收",
    "记录结果并归还",
  ],
  resources: [],
};

const adaptive: Template = {
  name: "多端适配",
  steps: [
    "列出目标平台和窗口尺寸",
    "定义断点与各端主操作",
    "实现布局与状态恢复",
    "验证触控、键鼠和大字体",
    "截图对比并记录差异",
  ],
  resources: [],
};

export function ProjectForm({
  hub,
  project,
  close,
  seed,
  idea,
}: {
  hub: Hub;
  project?: Project;
  close: () => void;
  seed?: string;
  idea?: Idea;
}) {
  const { board, edit } = hub;
  const [revision, setRevision] = useState(board.revision);
  const [existing, setExisting] = useState(false);
  const [path, setPath] = useState("");
  const [name, setName] = useState(project?.name ?? "");
  const [goal, setGoal] = useState(project?.goal ?? idea?.text ?? "");
  const [agent, setAgent] = useState(project?.agent ?? "");
  const [later, setLater] = useState(project?.later ?? "");
  const [blocker, setBlocker] = useState(project?.blocker ?? "");
  const [acceptance, setAcceptance] = useState(project?.acceptance ?? "");
  const [template, setTemplate] = useState("");
  const [steps, setSteps] = useState(project?.steps ?? standard.steps);
  const { tools, loading, warnings } = useTools(board);
  const [manual, setManual] = useState(project?.resources ?? (seed ? [seed] : []));
  const [excluded, setExcluded] = useState<string[]>([]);
  const [automatic, setAutomatic] = useState(true);
  const [flow, setFlow] = useState("");
  const creating = !existing && !project;
  const auto =
    creating && automatic
      ? recommend(tools, [name, goal, flow].join(" "), manual).filter((id) => !excluded.includes(id))
      : [];
  const resources = [...manual, ...auto];
  const picked = tools.filter((t) => resources.includes(t.id));
  const visible = tools.filter((t) => resources.includes(t.id) || excluded.includes(t.id));
  function choose(id: string, checked: boolean) {
    setExcluded((prev) => (checked ? prev.filter((v) => v !== id) : [...prev, id]));
    setManual((prev) => (checked ? [...prev, id] : prev.filter((v) => v !== id)));
  }
  function option(t: (typeof tools)[number]) {
    return (
      <label className="ph-check" key={t.id} title={t.target}>
        <input
          type="checkbox"
          checked={resources.includes(t.id)}
          onChange={(e) => choose(t.id, e.target.checked)}
        />
        {t.name}{" "}
        <small>
          {auto.includes(t.id) ? "自动 · " : ""}
          {kinds[t.kind]}
        </small>
      </label>
    );
  }
  const completed = project?.completed ?? 0;
  const builtins = [standard, android, adaptive];
  const templates = [...builtins, ...board.templates];
  const plan = { resources, steps: steps.map((s) => s.trim()) };
  function reorder(i: number, direction: number) {
    const next = [...steps];
    next.splice(i + direction, 0, ...next.splice(i, 1));
    setSteps(next);
  }
  async function saveTemplate() {
    const label = template.trim();
    if (!label) return;
    if (board.templates.some((t) => t.name === label) && !window.confirm("替换同名模板？")) return;
    const result = await edit({ action: "template", name: label, ...plan }, revision);
    if (result) {
      setRevision(result.revision);
      hub.notify("已保存流程和资源选择");
    }
  }
  return (
    <form
      className="ph-box ph-stack"
      onSubmit={async (e) => {
        e.preventDefault();
        const fields = { ...plan, goal: goal.trim(), agent: agent.trim() };
        const saved = await edit(
          project
            ? {
                action: "update",
                project: project.id,
                ...fields,
                acceptance: acceptance.trim(),
                later: later.trim(),
                blocker: blocker.trim(),
              }
            : {
                action: "create",
                idea: idea?.id,
                name: name.trim(),
                path: existing ? path.trim() : null,
                ...fields,
              },
          revision,
        );
        if (saved) {
          if (project) close();
          else hub.navigate("projects", saved.projects[0].id);
        }
      }}
    >
      <div className="ph-row">
        <h2>{project ? "编辑 · " + project.name : "添加项目"}</h2>
        <button className="ph-link" type="button" onClick={close}>
          取消
        </button>
      </div>
      {!project && (
        <>
          <div className="ph-row">
            {["新建项目", "登记已有目录"].map((title, i) => (
              <button
                type="button"
                key={title}
                aria-pressed={existing === !!i}
                onClick={() => setExisting(!!i)}
              >
                {title}
              </button>
            ))}
          </div>
          {existing ? (
            <LocalPath value={path} label="原项目目录" change={setPath} />
          ) : (
            <small>在 NeoFlow 的 projects 下建目录，自动生成 Codex 和 Claude 开工指引与所选 Skill 入口。</small>
          )}
        </>
      )}
      <div className="ph-pair">
        {!project && (
          <label>
            项目名称
            <input required maxLength={50} value={name} onChange={(e) => setName(e.target.value)} />
          </label>
        )}
        <label>
          交接给
          <input
            list="ph-agents"
            value={agent}
            placeholder="可选，记录负责人或会话"
            onChange={(e) => setAgent(e.target.value)}
          />
        </label>
        <datalist id="ph-agents">
          {["Codex", "Claude · CC Desk", "DeepSeek"].map((a) => (
            <option key={a}>{a}</option>
          ))}
        </datalist>
        {project && (
          <label>
            阻塞问题
            <input value={blocker} maxLength={500} onChange={(e) => setBlocker(e.target.value)} />
          </label>
        )}
      </div>
      <label>
        本轮目标
        <input
          required
          maxLength={200}
          value={goal}
          placeholder="这一次只做什么？"
          onChange={(e) => setGoal(e.target.value)}
        />
      </label>
      {project && (
        <div className="ph-pair">
          <label>
            完成条件
            <input value={acceptance} maxLength={500} onChange={(e) => setAcceptance(e.target.value)} />
          </label>
          <label>
            以后再做
            <input value={later} maxLength={500} onChange={(e) => setLater(e.target.value)} />
          </label>
        </div>
      )}
      {!completed && (
        <label>
          套用流程
          <select
            value=""
            onChange={(e) => {
              const t = templates[Number(e.target.value)];
              setSteps(t.steps);
              setFlow(t.name);
              setManual([...new Set([...t.resources, ...(seed ? [seed] : [])])]);
            }}
          >
            <option value="" disabled>
              选择模板 · 替换步骤和资源
            </option>
            {templates.map((t, i) => (
              <option value={i} key={i}>
                {i < builtins.length ? "内置 · " : ""}
                {t.name}
              </option>
            ))}
          </select>
        </label>
      )}
      <section className="ph-stack">
        <div className="ph-row">
          {creating ? (
            <label className="ph-check">
              <input type="checkbox" checked={automatic} onChange={(e) => setAutomatic(e.target.checked)} />
              <strong>自动复用</strong>
            </label>
          ) : (
            <strong>关联元工具</strong>
          )}
          <small>
            {loading
              ? "正在发现本机工具…"
              : creating
                ? "将注入 " +
                  picked.filter((t) => t.kind === "skill").length +
                  " 个 Skill · 共 " +
                  picked.length +
                  " 项"
                : "共 " + picked.length + " 项"}
          </small>
        </div>
        {warnings.length > 0 && <small>部分工具未能扫描，详情请查看元工具中心。</small>}
        {creating && <small>按项目名、目标和流程匹配，取消勾选即可排除。模拟器需借用后连接。</small>}
        <div className="ph-tool-options">{visible.map(option)}</div>
        <details>
          <summary>选择更多元工具 · {tools.length - visible.length}</summary>
          {Object.entries(kinds).map(([kind, title]) => {
            const available = tools.filter((t) => t.kind === kind && !visible.includes(t));
            return (
              available.length > 0 && (
                <div key={kind}>
                  <h3>{title}</h3>
                  <div className="ph-tool-options">{available.map(option)}</div>
                </div>
              )
            );
          })}
        </details>
      </section>
      <details>
        <summary>调整工作流 · {steps.length} 步</summary>
        {steps.map((s, i) => (
          <div className="ph-step" key={i}>
            <small>{i + 1}</small>
            <input
              value={s}
              maxLength={120}
              aria-label={"步骤 " + (i + 1)}
              disabled={i < completed}
              onChange={(e) => setSteps(steps.map((v, j) => (i === j ? e.target.value : v)))}
            />
            <button type="button" aria-label="上移" disabled={i <= completed} onClick={() => reorder(i, -1)}>
              ↑
            </button>
            <button
              type="button"
              aria-label="下移"
              disabled={i < completed || i === steps.length - 1}
              onClick={() => reorder(i, 1)}
            >
              ↓
            </button>
            <button
              type="button"
              aria-label="移除步骤"
              disabled={i < completed || steps.length <= Math.max(1, completed + 1)}
              onClick={() => setSteps(steps.filter((_, j) => j !== i))}
            >
              ×
            </button>
          </div>
        ))}
        <div className="ph-row">
          <button type="button" disabled={steps.length >= 64} onClick={() => setSteps([...steps, "新步骤"])}>
            ＋ 加一步
          </button>
          <input
            aria-label="模板名称"
            value={template}
            maxLength={80}
            placeholder="模板名称"
            onChange={(e) => setTemplate(e.target.value)}
          />
          <button type="button" onClick={saveTemplate} disabled={loading || hub.saving || !template.trim()}>
            另存模板
          </button>
        </div>
      </details>
      <div className="ph-row">
        <button className="primary" disabled={loading || hub.saving}>
          {project ? "保存修改" : existing ? "登记项目" : "创建项目"}
        </button>
        {!project && <small>新项目先进入「以后再做」。</small>}
      </div>
    </form>
  );
}
