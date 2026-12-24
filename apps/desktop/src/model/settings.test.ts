import { expect, it } from "vitest";
import {
  takeoverMessage, displayValue, parseValue, sections, shouldRestart, toggleState, validBackupKeep,
} from "./settings";

it("开关状态映射", () => {
  // 场景：拨动后按返回状态更新开关，混合状态显示半选和部分开启提示
  expect(toggleState("on")).toEqual({ checked: true, mixed: false });
  expect(toggleState("off")).toEqual({ checked: false, mixed: false });
  expect(toggleState("mixed")).toEqual({ checked: false, mixed: true });
});

it("设置项值的显示与解析", () => {
  // 场景：显示四类设置的当前值，写入保留原类型且不提交非法数字
  expect(displayValue("bool", false)).toBe(false);
  expect(parseValue("bool", true)).toBe(true);
  expect(displayValue("text", " 汉字 ")).toBe(" 汉字 ");
  expect(parseValue("text", "")).toBe("");
  expect(displayValue("number", null)).toBe("");
  expect(displayValue("number", 0)).toBe("0");
  expect(parseValue("number", "-0.25")).toBe(-0.25);
  for (const input of ["", " ", "3px", "Infinity", "1e999", "0x10"]) {
    expect(parseValue("number", input)).toBeUndefined();
  }
  const options = [{ label: "数字", value: 1 }, { label: "文本", value: "1" }];
  expect(displayValue("select", 1, options)).toBe("数字");
  expect(displayValue("select", "1", options)).toBe("文本");
  expect(parseValue("select", "0", options)).toBe(1);
  expect(parseValue("select", "1", options)).toBe("1");
  expect(parseValue("select", "2", options)).toBeUndefined();
});

it("数字超出范围视为无效", () => {
  // 场景：数字输入超出上下限时无效，边界可用，省略范围时不限（issue #011）
  const bounds = { min: 0, max: 240 };
  expect(parseValue("number", "999", [], bounds)).toBeUndefined();
  expect(parseValue("number", "-1", [], bounds)).toBeUndefined();
  expect(parseValue("number", "60", [], bounds)).toBe(60);
  expect(parseValue("number", "0", [], bounds)).toBe(0);
  expect(parseValue("number", "240", [], bounds)).toBe(240);
  expect(parseValue("number", "999")).toBe(999);
  expect(parseValue("number", "-1", [], { min: null, max: 0 })).toBe(-1);
});

it("是否询问重启", () => {
  // 场景：写入完成后只在核心库指明需要重启时询问
  expect(shouldRestart({ needs_restart: true })).toBe(true);
  expect(shouldRestart({ needs_restart: false })).toBe(false);
});

it("无适配时不显示设置区", () => {
  // 场景：无适配时全部隐藏，仅声明原文文件时只显示配置文件
  expect(sections({ configs: [], toggles: [], actions: [] })).toEqual([]);
  expect(sections({ configs: [{ settings: [] }], toggles: [], actions: [] })).toEqual(["configs"]);
  expect(sections({ configs: [{ settings: [{}] }], toggles: [{}], actions: [{}] }))
    .toEqual(["toggles", "settings", "configs", "actions"]);
});

it("备份份数校验", () => {
  // 场景：修改份数时只允许提交 1 到 100 的整数
  for (const n of [1, 10, 100]) expect(validBackupKeep(n)).toBe(true);
  for (const n of [0, -1, 2.5, 101, NaN]) expect(validBackupKeep(n)).toBe(false);
});

it("需要接管时显示按钮", () => {
  // 场景：只在 NeedsTakeover 时显示接管说明和按钮（issue #008）
  expect(takeoverMessage({ kind: "NeedsTakeover", message: "接管自启" })).toBe("接管自启");
  expect(takeoverMessage("普通错误")).toBeUndefined();
});
