import { expect, it } from "vitest";
import {
  comboFromKeyEvent, editTarget, keyboardGroups, ownerHint, ownerText, putCombo, searchRows, sortRows,
  targetWithCombo,
  type HotkeyRow,
} from "./hotkeys";

function row(overrides: Partial<HotkeyRow> = {}): HotkeyRow {
  return {
    app_id: "alpha", app_name: "甲软件", id: "capture", label: "截图",
    group: null, combo: "F9", source: "managed", editable: true, enabled: true,
    owners: ["甲软件"], conflict: false, error: null, candidates: [], certain: false, multiple: false,
    ...overrides,
  };
}

it("冲突的排在最前面", () => {
  // 场景：有冲突时，冲突的行排最前且相同组合相邻
  const rows = [
    row({ app_id: "a", app_name: "甲软件", id: "a", label: "甲", combo: "F9", conflict: true }),
    row({ app_id: "b", app_name: "乙软件", id: "b", label: "乙", combo: "F3" }),
    row({ app_id: "c", app_name: "丙软件", id: "c", label: "丙", combo: "Ctrl+K", conflict: true }),
    row({ app_id: "d", app_name: "丁软件", id: "d", label: "丁", combo: "F9", conflict: true }),
    row({ app_id: "e", app_name: "戊软件", id: "e", label: "戊", combo: "Ctrl+K", conflict: true }),
  ];
  const sorted = sortRows(rows);
  expect(sorted.slice(0, 4).every(item => item.conflict)).toBe(true);
  expect(sorted[0].combo).toBe(sorted[1].combo);
  expect(sorted[2].combo).toBe(sorted[3].combo);
  expect(sorted[0].combo).not.toBe(sorted[2].combo);
  expect(sorted[4].combo).toBe("F3");
});

it("按软件功能和按键搜索", () => {
  // 场景：搜「f9」「截图」或软件名，都能找到对应行
  const rows = [
    row({ app_id: "snow", app_name: "SnowShot", id: "shot", label: "截图", combo: "F9" }),
    row({ app_id: "quick", app_name: "快捷键提示", id: "quick", label: "速查面板", combo: "Ctrl+Alt+K" }),
  ];
  expect(searchRows(rows, "f9").map(item => item.id)).toEqual(["shot"]);
  expect(searchRows(rows, "截图").map(item => item.id)).toEqual(["shot"]);
  expect(searchRows(rows, "SnowShot").map(item => item.id)).toEqual(["shot"]);
  expect(searchRows(rows, "ctrl + alt + k").map(item => item.id)).toEqual(["quick"]);
  expect(searchRows(rows, "CTRL+ALT+K").map(item => item.id)).toEqual(["quick"]);
});

it("按键录入转成标准写法", () => {
  // 场景：按下 Ctrl+Alt+K 得到标准写法，只按修饰键不算
  expect(comboFromKeyEvent({ key: "k", ctrlKey: true, altKey: true })).toBe("Ctrl+Alt+K");
  expect(comboFromKeyEvent({ key: "K", code: "KeyK", ctrlKey: true, altKey: true })).toBe("Ctrl+Alt+K");
  expect(comboFromKeyEvent({ key: "Control", code: "ControlLeft", ctrlKey: true })).toBeNull();
  expect(comboFromKeyEvent({ key: "Alt", altKey: true })).toBeNull();
  expect(comboFromKeyEvent({ key: "Shift", shiftKey: true })).toBeNull();
  expect(comboFromKeyEvent({ key: "Meta", metaKey: true })).toBeNull();
  expect(comboFromKeyEvent({ key: "Escape" })).toBe("Esc");
  expect(comboFromKeyEvent({ key: "1", code: "Digit1", shiftKey: true })).toBe("Shift+1");
});

it("占用者文字", () => {
  // 场景：占用者未知、确定、多个候选，文字各不相同
  const unknown = row({
    app_id: "", app_name: "", id: "", label: "", source: "external", editable: false,
    combo: "Ctrl+Alt+T", candidates: [], certain: false,
  });
  const certain = row({
    app_id: "", app_name: "", id: "", label: "", source: "external", editable: false,
    combo: "Ctrl+Alt+T", candidates: ["SnowShot"], certain: true,
  });
  const possible = row({
    app_id: "", app_name: "", id: "", label: "", source: "external", editable: false,
    combo: "Ctrl+Alt+T", candidates: ["甲软件", "乙软件"], certain: false,
  });
  expect(ownerText(unknown)).toBe("占用者未知");
  expect(ownerHint(unknown)).toBe("退出可疑软件后会自动认出");
  expect(ownerText(certain)).toBe("SnowShot");
  expect(ownerHint(certain)).toBe("");
  expect(ownerText(possible)).toBe("可能是 甲软件 或 乙软件");
  expect(new Set([ownerText(unknown), ownerText(certain), ownerText(possible)]).size).toBe(3);
});

it("键盘分组按修饰键去重计数", () => {
  // 场景：键盘图分组时相同修饰键与键位只计一次
  const rows = [
    row({ id: "a", combo: "F9" }),
    row({ id: "b", combo: "Ctrl+Alt+K" }),
    row({ id: "c", combo: "Ctrl+Alt+K" }),
    row({ id: "d", combo: "Ctrl+Alt+L" }),
  ];
  expect(keyboardGroups(rows).filter(group => group.count > 0)).toEqual([
    { modifiers: "", label: "单独按", count: 1 },
    { modifiers: "Ctrl+Alt", label: "Ctrl+Alt", count: 2 },
  ]);
});

it("改的是点中的那一组", () => {
  // 场景：功能有两组快捷键，点第二组改成别的，第一组不动；只能设一组的直接换掉
  const rows = [
    row({ id: "shot", combo: "F9", multiple: true }),
    row({ id: "shot", combo: "F3", multiple: true }),
  ];
  const target = editTarget(rows, rows[1]);
  expect(target.slot).toBe(1);
  expect(putCombo(target.combos, target.slot, "F8")).toEqual(["F9", "F8"]);
  expect(putCombo(target.combos, 0, "F8")).toEqual(["F8", "F3"]);
  expect(putCombo(target.combos, 2, "F8")).toEqual(["F9", "F3", "F8"]);
  expect(putCombo(target.combos, 1, "F9")).toEqual(["F9"]);
  expect(targetWithCombo(target, "F8").combos).toEqual(["F9", "F3", "F8"]);
  const single = editTarget([row()], row());
  expect(targetWithCombo(single, "F8")).toMatchObject({ combos: ["F8"], slot: 0 });
});
