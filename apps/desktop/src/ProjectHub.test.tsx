import { expect, test } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import { App } from "./App";
import { relatedVersions } from "./Experience";
import { Home, type Hub } from "./ProjectHub";
import { handoff, linkedResources, projectProgress, status, type Project } from "./model/projects";

test("侧栏直达功能经验库并能找到检索遗漏的同源记录", () => {
  // 场景：只搜到一个版本时，可以对照同项目同文件的其他版本，空路径和其他项目不参与
  const html = renderToStaticMarkup(<App themeError="" setPrefs={() => {}} />);
  expect(html).toContain("功能经验库");
  const first = { id: "a", project: "p1", source: "src/Bar.kt" };
  const second = { ...first, id: "b" };
  const other = { ...first, id: "c", project: "p2" };
  expect(relatedVersions(first, [first, second, other])).toEqual([second]);
  expect(relatedVersions({ ...first, source: "" }, [{ ...second, source: "" }])).toEqual([]);
});

test("桌面保留原入口并增加开发中枢", () => {
  // 场景：首次打开时原有六个入口和新增页面都可访问。
  const html = renderToStaticMarkup(<App themeError="" setPrefs={() => {}} />);
  for (const title of [
    "我的软件",
    "发现",
    "消息中心",
    "快捷键",
    "Agent 动态",
    "设置",
    "首页",
    "我的项目",
    "元工具中心",
  ])
    expect(html).toContain(title);
});

test("合并项目汇总依赖，脚本按项目名精确归属", () => {
  // 场景：同名前缀的脚本与合并项同时存在，项目只显示自己的进度和去重的共用资源。
  const p = { id: "p1", name: "日程", resources: ["r1"] } as Project;
  const other = { ...p, id: "p2", parent: "p1", resources: ["r1", "r2"] };
  expect(linkedResources([p, other], p)).toEqual(["r1", "r2"]);
  const row = {
    id: "a",
    project: "日程",
    job: "build",
    seq: 2,
    status: "failed" as const,
    text: "未通过",
    updated: "2026-01-01",
  };
  expect(projectProgress(p, [{ ...row, project: "日程桌面" }, row])?.text).toBe("未通过");
  expect(projectProgress(p, [{ ...row, project: "日程桌面" }])).toBeUndefined();
});

const sample: Project = {
  id: "p4",
  name: "日程",
  goal: "待确定本轮目标",
  acceptance: "待确定本轮目标",
  agent: "",
  later: "",
  blocker: "",
  path: "/projects/demo",
  steps: ["检查提醒", "测试"],
  completed: 0,
  stage: "later",
  parent: null,
  resources: ["r1"],
};

test("首页直接展示待推进项目和上次提交", () => {
  // 场景：全部项目都在默认阶段，首页即可看到工程和动态、填写目标或查进度（issue #031）
  const hub = {
    board: {
      projects: [
        sample,
        { ...sample, id: "p5", name: "画板" },
        { ...sample, id: "p6", name: "旧工程", stage: "archived" },
      ],
      resources: [],
      queue: [],
      limit: 3,
    },
    progress: [],
    apps: [],
    busy: {},
  } as unknown as Hub;
  const html = renderToStaticMarkup(<Home hub={hub} commits={{ p4: "2026-12-31 修复提醒" }} />);
  for (const text of ["日程", "画板", "2026-12-31 修复提醒", "复制查进度指令", "这次想做什么"])
    expect(html).toContain(text);
  expect(html).not.toContain("旧工程");
  expect(html).not.toContain("待确定本轮目标");
});

test("交接指令区分查进度和执行任务", () => {
  // 场景：选定一个项目复制指令，查进度只读，任务明确当前步骤、共用资源及本机上报方法（issue #031）
  const check = handoff(sample, "", "nf-1");
  expect(check).toContain("只读");
  expect(check).not.toContain("待确定本轮目标");
  const task = handoff({ ...sample, name: "Sam's", completed: 1 }, "修好提醒", "nf-2");
  for (const text of [
    "修好提醒",
    "/projects/demo",
    "当前步骤：测试",
    "neoflow project brief p4",
    "复用",
    "neoflow message report --project 'Sam''s' --job nf-2",
    "--seq 2 done",
    "failed",
  ])
    expect(task).toContain(text);
  expect(task).not.toContain("待确定本轮目标");
});

test("任务指令主动检索可复用经验并在收工时留下结果", () => {
  // 场景：从项目首页复制开发指令，已有项目也能使用跨端经验工具，查进度不触发收录
  const task = handoff(sample, "增加顶部状态", "nf-3");
  expect(task).toContain("search_experience");
  expect(task).toContain("record_reuse");
  expect(handoff(sample, "", "nf-4")).not.toContain("save_experience");
});

test("查询进度收到结果后保留真实排期", () => {
  // 场景：AI 查进度结束，首页标出已回报，项目仍按原排期处理（issue #031）
  const report = {
    project: "日程",
    id: "a",
    updated: "2027-01-01",
    status: "done" as const,
    text: "等待实机",
    job: "nf-ai-abc123",
    seq: 2,
  };
  expect(status(sample, [], report)).toBe("AI 已回报");
  expect(status(sample, [], { ...report, job: "build-01" })).toBe("脚本已完成");
});
