import type { Progress } from "./messages";

export const stages = { active: "本轮推进", later: "以后再做", done: "已完成", archived: "已归档" };
export type Stage = keyof typeof stages;
export const kinds = {
  skill: "Skill",
  component: "组件",
  environment: "开发环境",
  software: "我的软件",
  device: "共享设备",
};
export type Kind = keyof typeof kinds;
export type Resource = { id: string; name: string; kind: Kind; target: string };
export type Template = { name: string; steps: string[]; resources: string[] };
export type Project = Template & {
  id: string;
  path: string;
  goal: string;
  acceptance: string;
  later: string;
  blocker: string;
  agent: string;
  stage: Stage;
  completed: number;
  parent: string | null;
};
export type Ticket = { ticket: string; project: string; resource: string; owner: string };
export type Idea = { id: string; text: string };
export type Board = {
  ideas: Idea[];
  revision: number;
  limit: number;
  projects: Project[];
  resources: Resource[];
  templates: Template[];
  queue: Ticket[];
};

export function projectGoal(p: Project) {
  return p.goal === "待确定本轮目标" ? "" : p.goal;
}

export function handoff(p: Project, goal: string, job: string) {
  // PowerShell 的单引号字符串也识别弯引号。项目名按字面值传给消息中心。
  const name = p.name.replace(/['‘’‚‛]/g, "$&$&");
  const option = name.startsWith("-") ? "--project=" : "--project ";
  const report = "neoflow message report " + option + "'" + name + "' --job " + job;
  return [
    "项目「" + p.name + "」，本机目录 " + p.path + "。先核对项目规则，目录或项目不匹配时请停下说明。",
    goal
      ? "本次目标：" +
        goal +
        "。当前步骤：" +
        p.steps[p.completed] +
        "。按项目流程推进，验证结果，说明还差什么。"
      : "只读检查项目的最近提交、工作区和已有记录。用三句话告诉我做到哪了、卡在哪、下一步最值得做什么。保留工程原状。",
    "运行 neoflow project brief " + p.id + " 核对最新目标、工作流与资源。优先复用已有 Skill、组件和环境。",
    goal && "按需求描述用 search_experience 或 neoflow project experience search 查相似功能，核对源码和排除条件。复用后用 record_reuse 留下结果，新经验用 save_experience 保存草稿。",
    goal && "需要设备时按指引排队，取得使用权后再使用，结束后归还。遇到阻塞先报告。",
    p.blocker && "已知阻塞：" + p.blocker,
    "请用本机 PowerShell 向 NeoFlow 上报进度，结束时将第二条的文字换成实际结论和下一步，遇阻把 done 改成 failed。",
    report + " --seq 1 running '" + (goal ? "正在推进" : "正在核对进度") + "'",
    report + " --seq 2 done '实际结论和下一步'",
    "若本机命令不可用，在对话里给出结果和原因。",
  ]
    .filter(Boolean)
    .join("\n");
}

export function linkedResources(projects: Project[], p: Project) {
  const children = projects.filter((child) => child.parent === p.id);
  return [...new Set([p, ...children].flatMap((item) => item.resources))];
}

export function projectProgress(project: Project, progress: Progress[]) {
  return progress.find((row) => row.project === project.name);
}

export function status(p: Project, queue: Ticket[], report?: Progress) {
  if (p.blocker) return "有阻塞";
  const position = queue.findIndex((t) => t.project === p.id);
  if (position >= 0) return position === 0 ? "占用设备" : "设备排队";
  if (p.stage === "done") return "已完成";
  if (report?.job.startsWith("nf-ai-"))
    return { failed: "AI 遇阻", running: "AI 处理中", done: "AI 已回报", cancelled: "AI 已取消" }[
      report.status
    ];
  if (report)
    return { failed: "脚本失败", running: "脚本运行中", done: "脚本已完成", cancelled: "脚本已取消" }[
      report.status
    ];
  return stages[p.stage];
}
