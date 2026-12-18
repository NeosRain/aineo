import { describe, expect, it } from "vitest";
import { t } from "./i18n";

describe("界面文字字典", () => {
  it("按键取到中文文字", () => {
    // 场景：界面要显示占位文字，按键取字典，应该得到中文原文
    expect(t("app.placeholder")).toBe("aineo · 界面开发中");
  });
});
