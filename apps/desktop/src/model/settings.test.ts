import { expect, it } from "vitest";
import {
  groupSettings, groupSummary, isExpanded, type Setting, type Toggle,
  takeoverMessage, displayValue, parseValue, shouldRestart, toggleState, validBackupKeep,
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

const item = (id: string, group: string | null = null) => ({ id, group, label: id, help: null });
const toggle = (state: Toggle["state"], group: string | null = null): Toggle =>
  ({ ...item("power", group), state, parts: [] });
const setting = (kind: Setting["kind"], value: Setting["value"], group: string | null = null): Setting =>
  ({ ...item(kind, group), kind, value, is_default: false, order: 0, min: null, max: null, options: [] });

it("按首次出现的顺序分组", () => {
  // 场景：先看开关、设置再看操作，同组汇合，未分组操作单独置顶，配置错误归属使用它的卡片。
  const view = {
    toggles: [toggle("on", "乙"), toggle("mixed")],
    configs: [{ id: "data", path: "data.json", exists: true, error: "读取失败",
      settings: [setting("text", null, "甲"), setting("bool", true, "乙"), setting("number", 3)] }],
    actions: [item("reset"), item("sync", "丙"), item("check", "乙")],
  };
  const { actions, cards } = groupSettings(view);
  expect(actions.map(a => a.id)).toEqual(["reset"]);
  expect(cards.map(c => c.group)).toEqual([null, "乙", "甲", "丙"]);
  expect(cards.map(c => c.settings.map(s => s.kind))).toEqual([["number"], ["bool"], ["text"], []]);
  expect(cards.map(c => c.errors)).toEqual([["读取失败"], ["读取失败"], ["读取失败"], []]);
  expect(cards[1].toggles[0].state).toBe("on");
  expect(cards[1].actions[0].id).toBe("check");
  expect(groupSettings({ toggles: [], configs: [], actions: [item("run")] }).cards).toEqual([]);
});

it("交错声明的设置按清单顺序分组", () => {
  // 场景：先声明的设置属于第二个配置文件，按设置声明顺序确定分组和组内次序。
  const config = { path: "", exists: true, error: null };
  const { cards } = groupSettings({ actions: [], toggles: [], configs: [
    { ...config, id: "a", settings: [{ ...setting("text", "a", "甲"), order: 1 },
      { ...setting("text", "b", "乙"), order: 2 }] },
    { ...config, id: "b", settings: [{ ...setting("text", "c", "乙"), order: 0 }] },
  ] });
  expect(cards.map(c => c.group)).toEqual(["乙", "甲"]);
  expect(cards[0].settings.map(s => s.value)).toEqual(["c", "b"]);
});

it("收起时显示摘要", () => {
  // 场景：布尔设置和开关合计，部分开启不算开着，非布尔项和操作单列。
  const empty = { group: null, toggles: [], settings: [], actions: [], errors: [] };
  expect(groupSummary(empty)).toBe("");
  expect(groupSummary({ ...empty, toggles: [toggle("on")] })).toBe("已开启");
  expect(groupSummary({ ...empty, settings: [setting("bool", false)] })).toBe("已关闭");
  expect(groupSummary({ ...empty, toggles: [toggle("off"), toggle("mixed")] })).toBe("2 个都关着");
  expect(groupSummary({ ...empty, toggles: [toggle("on")], settings: [setting("bool", true)] })).toBe("2 个都开着");
  expect(groupSummary({ ...empty, toggles: [toggle("on"), toggle("mixed")],
    settings: [setting("bool", true), setting("text", ""), setting("number", 4)],
    actions: [item("run")] })).toBe("2/3 开着 · 2 项设置 · 1 个操作");
});

it("未设置的布尔项不算关着", () => {
  // 场景：空布尔项单列，默认值参与开关合计，其他设置和操作仍在后面（issue #017）
  const card = { group: null, toggles: [], actions: [], errors: [] };
  const unset = setting("bool", null);
  const on = { ...setting("bool", true), is_default: true };
  expect(groupSummary({ ...card, settings: [unset] })).toBe("1 项未设置");
  expect(groupSummary({ ...card, settings: [setting("bool", false), unset, unset, unset, unset, unset] }))
    .toBe("已关闭 · 5 项未设置");
  expect(groupSummary({ ...card, toggles: [toggle("off")], settings: [on, unset, setting("text", null)],
    actions: [item("run")] })).toBe("1/2 开着 · 1 项未设置 · 1 项设置 · 1 个操作");
});

it("默认展开与记住展开状态", () => {
  // 场景：首张默认展开，没有卡片则展开更多，保存的选择可覆盖默认，错误或接管提示强制展开。
  const keys = ["settings", "group:甲"];
  expect(isExpanded("settings", keys, {})).toBe(true);
  expect(isExpanded("group:甲", keys, {})).toBe(false);
  expect(isExpanded("more", keys, {})).toBe(false);
  expect(isExpanded("more", [], {})).toBe(true);
  expect(isExpanded("technical", [], {})).toBe(false);
  expect(isExpanded("settings", keys, { settings: false })).toBe(false);
  expect(isExpanded("group:甲", keys, { "group:甲": true })).toBe(true);
  expect(isExpanded("settings", keys, { settings: false }, true)).toBe(true);
});

it("快捷键按逗号显示和提交", () => {
  // 场景：多组按键组合用逗号分隔，空输入清空。
  expect(displayValue("hotkey", ["F3", "Alt+K"])).toBe("F3, Alt+K");
  expect(parseValue("hotkey", " F3, Alt+K ")).toEqual(["F3", "Alt+K"]);
  expect(parseValue("hotkey", " ")).toEqual([]);
});
