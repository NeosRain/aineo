import { expect, test } from "vitest";
import { filterCatalog, statusLabel } from "./catalog";

test("搜索词和主分类同时过滤", () => {
  // 场景：按仓库、简介或标签搜索，大小写和首尾空格不影响结果，主分类同时生效
  const item = { id: "a", name: "示例", category: "AI", description: "绘图", tags: ["画布"], repo: "org/Draw" };
  const items = [item, { ...item, id: "b", category: "开发" }];
  expect(filterCatalog(items, " DRAW ", "AI")).toEqual([item]);
  expect(filterCatalog(items, "画布", "")).toEqual(items);
  expect(filterCatalog(items, "绘图", "开发")).toEqual([items[1]]);
  expect(filterCatalog(items, "未知", "")).toEqual([]);
});

test("按本机状态展示按钮", () => {
  // 场景：未安装、已安装和可更新的软件分别展示对应的按钮
  expect(statusLabel("available")).toBe("安装");
  expect(statusLabel("installed")).toBe("已安装");
  expect(statusLabel("updatable")).toBe("更新");
});
