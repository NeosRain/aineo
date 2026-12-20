import { expect, test } from "vitest";
import { dayLabel, actionName } from "./activity";

test("按本地日期分组", () => {
  // 场景：跨年浏览动态，今天和昨天用相对日期，更早显示年月日
  const now = new Date(2026, 0, 1);
  expect(dayLabel(now.getTime() / 1000, now)).toBe("今天");
  expect(dayLabel(new Date(2025, 11, 31, 23).getTime() / 1000, now)).toBe("昨天");
  expect(dayLabel(new Date(2025, 11, 30).getTime() / 1000, now)).toBe("2025-12-30");
});

test("操作名称", () => {
  // 场景：已知操作显示中文，未知操作原样保留
  expect(actionName("set_toggle")).toBe("切换开关");
  expect(actionName("set_app_connection")).toBe("指定 API 连接");
  expect(actionName("future")).toBe("future");
});
