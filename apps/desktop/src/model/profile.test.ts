import { expect, test } from "vitest";
import { rowStyle, applyLabel } from "./profile";

test("对比表区分改动相同和跳过并只统计改动", () => {
  // 场景：三种行同时出现，突出改动、灰显相同项、说明跳过原因，按钮显示改动数
  expect(rowStyle("change").fontWeight).toBe(600);
  expect(rowStyle("same").opacity).toBe(0.6);
  expect(rowStyle("skip", "类型错误").text).toBe("跳过 · 类型错误");
  expect(applyLabel(["change", "same", "skip"])).toBe("套用 1 项");
  expect(applyLabel(["same"])).toBe("无需套用");
});
