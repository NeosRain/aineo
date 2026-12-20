import { expect, it } from "vitest";
import { resolveTheme } from "./theme";

it("解析主题", () => {
  // 场景：跟随系统时随深浅色变化，手动选择时保持指定主题（issue #006）
  expect(resolveTheme("system", true)).toBe("dark");
  expect(resolveTheme("system", false)).toBe("light");
  for (const dark of [true, false]) {
    expect(resolveTheme("dark", dark)).toBe("dark");
    expect(resolveTheme("light", dark)).toBe("light");
  }
});
