import { expect, it } from "vitest";
import {
  groupByCategory, homepageLabel, filterApps, groupByTags, iconColor, iconButtonProps, sourceLabel, statusLabel,
  listStatus, pickSelected, type AppView,
} from "./apps";

const app: AppView = {
  id: "studio", name: "Whisper", version: "v1", description: "Audio 字幕",
  tags: ["Voice"], source: "local", ui: false, running: false, external: false,
};

it("默认选中与卸载后改选", () => {
  // 场景：默认选中首项，保留有效选择，卸载后改选首项，空列表清空选择（issue #006）
  const apps = [app, { ...app, id: "notes" }];
  expect(pickSelected(apps, null)).toBe("studio");
  expect(pickSelected(apps, "notes")).toBe("notes");
  expect(pickSelected([app], "notes")).toBe("studio");
  expect(pickSelected([], "studio")).toBeNull();
});

it("列表状态文字", () => {
  // 场景：未运行时显示来源，运行中区分是否由外部启动（issue #006）
  expect(listStatus(app)).toBe("本地 · 未运行");
  expect(listStatus({ ...app, source: "git" })).toBe("Git · 未运行");
  expect(listStatus({ ...app, running: true })).toBe("运行中");
  expect(listStatus({ ...app, running: true, external: true })).toBe("运行中（外部启动）");
});

it("图标按钮都有aria-label", () => {
  // 场景：导航、窗口、更多和启停按钮的名称与提示一致（issue #005、#006）
  for (const [key, name] of [
    ["library", "我的软件"], ["discover", "发现"], ["agent", "Agent 动态"], ["settings", "设置"],
    ["byTags", "按标签分组"], ["minimize", "最小化"], ["toggleMaximize", "最大化或还原"], ["close", "关闭"], ["more", "更多"],
    ["launch", "启动"], ["stop", "停止"],
  ] as const) {
    expect(iconButtonProps(key)).toEqual({ title: name, "aria-label": name });
  }
});

it("运行状态区分外部启动", () => {
  // 场景：只有外部启动的软件在运行状态旁标出来源（issue #004）
  expect(statusLabel(app)).toBe("未运行");
  expect(statusLabel({ ...app, running: true })).toBe("运行中");
  expect(statusLabel({ ...app, running: true, external: true })).toBe("运行中（外部启动）");
});

it("按标签分组且未分类在最后", () => {
  // 场景：先读到没标签的软件，分组后未分类仍排在最后
  const other = { ...app, id: "notes", tags: [] };
  expect(groupByTags([other, app])).toEqual([
    { tag: "Voice", apps: [app] }, { tag: "未分类", apps: [other] },
  ]);
});

it("多标签软件出现在每个组", () => {
  // 场景：同一软件有两个标签，每个组都能找到它
  const multi = { ...app, tags: ["语音", "视频"] };
  expect(groupByTags([multi])).toEqual([
    { tag: "语音", apps: [multi] }, { tag: "视频", apps: [multi] },
  ]);
});

it("搜索匹配名字ID描述和标签", () => {
  // 场景：分别搜索名字、ID、描述或标签的片段，大小写不影响结果
  for (const query of ["whis", "STU", "字幕", "voice", " AUDIO "]) {
    expect(filterApps([app], query)).toEqual([app]);
  }
  expect(filterApps([app], "git")).toEqual([]);
  expect(filterApps([app], "")).toEqual([app]);
});

it("图标颜色由id固定决定", () => {
  // 场景：同一 ID 颜色固定，几个不同软件应有不同颜色
  const color = iconColor("studio");
  expect(iconColor("studio")).toBe(color);
  expect(new Set(["studio", "notes", "comfyui"].map(iconColor)).size).toBe(3);
});

it("来源显示为中文标签", () => {
  // 场景：四种清单来源在界面上显示对应的简短标签
  expect(sourceLabel("local")).toBe("本地");
  expect(sourceLabel("copy")).toBe("拷贝");
  expect(sourceLabel("github-release")).toBe("GitHub");
  expect(sourceLabel("git")).toBe("Git");
});

it("主分类按名单排序且未分类最后", () => {
  // 场景：主分类顺序独立于标签，搜索可匹配两者
  const dev = { ...app, category: "开发" };
  const ai = { ...app, category: "AI" };
  expect(groupByCategory([app, dev, ai], ["AI", "开发"])).toEqual([
    {tag:"AI", apps:[ai]}, {tag:"开发", apps:[dev]}, {tag:"未分类", apps:[app]},
  ]);
  expect(groupByTags([dev])).toEqual([{tag:"Voice", apps:[dev]}]);
  for (const q of ["开发","voice"]) expect(filterApps([dev], q)).toEqual([dev]);
});
it("主页按钮识别域名", () => {
  // 场景：仅 GitHub 主站显示 GitHub，无主页时隐藏
  expect(homepageLabel("https://github.com/org/demo")).toBe("GitHub");
  expect(homepageLabel("http://github.com.example.org")).toBe("主页");
  expect(homepageLabel()).toBeNull();
});
