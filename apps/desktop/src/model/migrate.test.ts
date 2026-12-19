import { expect, it } from "vitest";
import { migrationButton } from "./migrate";

it("可迁移时启用按钮", () => {
  // 场景：预演未发现限制，可执行迁移
  expect(migrationButton({})).toEqual({ action: "migrate", disabled: false });
});

it("不能迁移时显示原因", () => {
  // 场景：安装版按钮禁用并解释原因
  expect(migrationButton({ reason: "安装版软件不建议迁移" })).toEqual({
    action: "migrate", disabled: true, title: "安装版软件不建议迁移",
  });
});

it("已迁移时可以还原", () => {
  // 场景：有原位置时，提供还原
  expect(migrationButton({ migrated_from: "old" })).toEqual({ action: "restore", disabled: false });
});
