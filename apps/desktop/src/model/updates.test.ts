import { expect, test } from "vitest";
import { updateTarget, resultMessage } from "./updates";

test("只标记当前版本仍可更新的软件", () => {
  // 场景：更新完成后，旧缓存不会重新点亮标记。
  const apps = [{ id: "demo", from: "v1", to: "v2" }];
  expect(updateTarget(apps, "demo", "v1")).toBe("v2");
  expect(updateTarget(apps, "other", "v1")).toBeUndefined();
  expect(updateTarget(apps, "demo", "v2")).toBeUndefined();
});

test("自我更新结果提示", () => {
  // 场景：重开时提示新版本或给出失败原因。
  expect(resultMessage({ ok: true, version: "1.2.3" })).toBe("已更新到 1.2.3");
  expect(resultMessage({ ok: false, error: "校验不符" })).toBe("更新 aineo 失败：校验不符");
});
