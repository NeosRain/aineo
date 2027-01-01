import { expect, test } from "vitest";
import { aligned, sameTarget, splitAt } from "./model/androidCompare";

test("同屏分辨率变化允许对齐，旋转或长宽比变化需重取", () => {
  // 场景：编码器缩放并对齐到偶数像素时，允许微小误差
  const base = { width: 1080, height: 2400 };
  expect(aligned(base, { width: 520, height: 1152 })).toBe(true);
  expect(aligned(base, { width: 2400, height: 1080 })).toBe(false);
  expect(aligned(base, { width: 1080, height: 1920 })).toBe(false);
});
test("项目、连接任一变化都不能复用截图基准", () => {
  // 场景：切换项目或同设备重连，只接受本项目同一次连接
  const base = { projectId: "p1", connection: "phone:7" };
  expect(sameTarget(base, "p1", "phone:7")).toBe(true);
  expect(sameTarget(base, "p2", "phone:7")).toBe(false);
  expect(sameTarget(base, "p1", "phone:8")).toBe(false);
  expect(sameTarget(base, "p1", "")).toBe(false);
});
test("拖过画面边缘能看完整单侧", () => {
  // 场景：画面带左右留白，按画面实际宽度计算分割比例
  expect(splitAt(150, { left: 100, width: 200 })).toBe(25);
  expect(splitAt(0, { left: 100, width: 200 })).toBe(0);
  expect(splitAt(350, { left: 100, width: 200 })).toBe(100);
});
