import { expect, test } from "vitest";
import { recommend } from "./model/tools";
import type { Resource } from "./model/projects";
const tools: Resource[] = [
  { id: "r1", kind: "device", name: "Android 模拟器", target: "Pixel_35" },
  { id: "r2", kind: "skill", name: "android-ui", target: "SKILL.md" },
  { id: "r3", kind: "component", name: "组件 · 液态玻璃", target: "glass" },
  { id: "r4", kind: "skill", name: "其他专用 · Android", target: "SKILL.md" },
  { id: "r5", kind: "device", name: "Android 模拟器 2", target: "Pixel_36" },
  { id: "r6", kind: "device", name: "测试手机", target: "phone" },
];
test("多端项目按目标注入公共技能并保留手动选择", () => {
  // 场景：初次创建提供开工技能，跨端时匹配具体平台并排除重复
  const rows: Resource[] = ["starter", "windows", "tablet", "qa", "flutter", "web", "desktop"].map((key) => ({
    name: key,
    id: key,
    kind: "skill",
    target: "builtin:" + key,
  }));
  expect(recommend(rows, "日程", [])).toEqual(["starter"]);
  expect(recommend(rows, "Flutter 平板多端适配", ["tablet"])).toEqual(["starter", "windows", "qa", "flutter"]);
});
test("安卓项目复用已有模拟器和匹配的技能组件", () => {
  // 场景：自动选择一个模拟器，避免带入其他项目专用资源
  expect(recommend(tools, "安卓日程 液态玻璃", [])).toEqual(["r1", "r2", "r3"]);
  expect(recommend(tools, "安卓日程", ["r5"])).toEqual(["r2"]);
  expect(recommend(tools, "桌面日程", [])).toEqual([]);
});
