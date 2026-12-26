import { renderToStaticMarkup } from "react-dom/server";
import { expect, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import { HotkeyEditor, HotkeyKeyboard, HotkeyList, HotkeyRowView, confirmHotkeys } from "./Hotkeys";
import { assignableFeatures, keyboardGroups, keyboardModel, targetWithCombo, type HotkeyRow } from "./model/hotkeys";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

function row(overrides: Partial<HotkeyRow> = {}): HotkeyRow {
  return {
    app_id: "alpha", app_name: "甲软件", id: "capture", label: "截图",
    group: null, combo: "F9", source: "managed", editable: true, enabled: true,
    owners: ["甲软件"], conflict: false, error: null, candidates: [], certain: false, multiple: false,
    ...overrides,
  };
}

it("没设的收起来", () => {
  // 场景：默认不列没设的，显示还有几个，点「没设的」能看到
  const rows = [
    row({ app_id: "alpha", app_name: "甲软件", id: "capture", label: "截图", combo: "F9" }),
    row({ app_id: "beta", app_name: "乙软件", id: "shot", label: "贴图", combo: null, owners: [], editable: true }),
  ];
  const html = renderToStaticMarkup(<HotkeyList rows={rows} filter="all" query=""
    onFilterChange={() => {}} onEdit={() => {}}/>);
  expect(html).toContain("截图");
  expect(html).not.toContain("贴图");
  expect(html).toContain("没设的");
  expect(html).toContain("还有 1 个没设");
  const unset = renderToStaticMarkup(<HotkeyList rows={rows} filter="unset" query=""
    onFilterChange={() => {}} onEdit={() => {}}/>);
  expect(unset).toContain("贴图");
  expect(unset).not.toContain("还有 1 个没设");
});

it("冲突时给出选择", () => {
  // 场景：和 aineo 里的软件冲突，三个选择都有；和外部软件或固定快捷键冲突，没有清空
  const target = { app_id: "alpha", app_name: "甲软件", id: "capture", label: "截图", combos: ["F9"], multiple: false, slot: 0 };
  const managed = row({
    app_id: "beta", app_name: "乙软件", id: "shot", label: "贴图",
    combo: "F9", source: "managed", editable: true, conflict: true,
  });
  const html = renderToStaticMarkup(<HotkeyEditor target={target}
    initialConflicts={[managed]} onClose={() => {}} onSaved={() => {}}/>);
  expect(html).toContain("F9 已被 乙软件 的「贴图」使用");
  expect(html).toContain("换一个");
  expect(html).toContain("清空对方的");
  expect(html).toContain("仍然保存");

  const external = row({
    app_id: "", app_name: "", id: "", label: "", combo: "F9", source: "external",
    editable: false, conflict: true, candidates: ["可疑软件"], certain: false,
  });
  const extHtml = renderToStaticMarkup(<HotkeyEditor target={target}
    initialConflicts={[external]} onClose={() => {}} onSaved={() => {}}/>);
  expect(extHtml).toContain("换一个");
  expect(extHtml).toContain("仍然保存");
  expect(extHtml).not.toContain("清空对方的");

  const fixed = row({
    app_id: "gamma", app_name: "丙软件", id: "pin", label: "置顶",
    combo: "F9", source: "fixed", editable: false, conflict: true,
  });
  const fixedHtml = renderToStaticMarkup(<HotkeyEditor target={target}
    initialConflicts={[fixed]} onClose={() => {}} onSaved={() => {}}/>);
  expect(fixedHtml).toContain("仍然保存");
  expect(fixedHtml).not.toContain("清空对方的");
});

it("键盘图按修饰键分组", () => {
  // 场景：键盘图按修饰键分组计数，占用的键带软件和功能名
  const rows = [
    row({ app_id: "snow", app_name: "SnowShot", id: "shot", label: "截图", combo: "F9" }),
    row({ app_id: "snow", app_name: "SnowShot", id: "pin", label: "贴图", combo: "F3" }),
    row({ app_id: "quick", app_name: "快捷键提示", id: "panel", label: "速查面板", combo: "Ctrl+Alt+K" }),
    row({ app_id: "quick", app_name: "快捷键提示", id: "lock", label: "锁定", combo: "Ctrl+Alt+L" }),
  ];
  expect(keyboardGroups(rows).filter(group => group.count > 0)).toEqual([
    { modifiers: "", label: "单独按", count: 2 },
    { modifiers: "Ctrl+Alt", label: "Ctrl+Alt", count: 2 },
  ]);
  const html = renderToStaticMarkup(<HotkeyKeyboard rows={rows} query="" onEdit={() => {}}/>);
  expect(html).toContain("单独按");
  expect(html).toContain("Ctrl+Alt");
  expect(html).toContain("SnowShot · 截图");
  expect(html).toContain("截图");
  expect(html).toContain("贴图");
  expect(html).toMatch(/单独按<\/span>\s*<span[^>]*>2<\/span>/);
  expect(html).toMatch(/Ctrl\+Alt<\/span>\s*<span[^>]*>2<\/span>/);
});

it("放不下的键列在其他键", () => {
  // 场景：放不下的键被占用时列在其他键
  const rows = [row({
    app_id: "num", app_name: "小键盘软件", id: "num0", label: "数字零", combo: "Numpad0",
  })];
  const model = keyboardModel(rows, "");
  expect(model.others).toHaveLength(1);
  expect(model.others[0].combo).toBe("Numpad0");
  const html = renderToStaticMarkup(<HotkeyKeyboard rows={rows} query="" onEdit={() => {}}/>);
  expect(html).toContain("其他键");
  expect(html).toContain("Numpad0");
  expect(html).toContain("数字零");
});

it("不能改的没有入口", () => {
  // 场景：固定快捷键和外部占用的行没有修改入口
  const rows = [
    row({ app_id: "alpha", app_name: "甲软件", id: "pin", label: "置顶",
      combo: "Ctrl+Shift+T", source: "fixed", editable: false }),
    row({ app_id: "", app_name: "", id: "", label: "", combo: "Ctrl+Alt+T",
      source: "external", editable: false, owners: [], candidates: [], certain: false }),
    row({ app_id: "beta", app_name: "乙软件", id: "shot", label: "截图",
      combo: "F9", source: "managed", editable: true }),
  ];
  const fixedHtml = renderToStaticMarkup(<HotkeyRowView row={rows[0]} onEdit={() => {}}/>);
  expect(fixedHtml).not.toContain("<button");
  expect(fixedHtml).toContain("不能改");
  const externalHtml = renderToStaticMarkup(<HotkeyRowView row={rows[1]} onEdit={() => {}}/>);
  expect(externalHtml).not.toContain("<button");
  expect(externalHtml).toContain("其他软件占用");
  expect(externalHtml).toContain("占用者未知");
  expect(externalHtml).toContain("退出可疑软件后会自动认出");
  const editableHtml = renderToStaticMarkup(<HotkeyRowView row={rows[2]} onEdit={() => {}}/>);
  expect(editableHtml).toContain("<button");
  expect(editableHtml).toContain("F9");
  const listHtml = renderToStaticMarkup(<HotkeyList rows={rows} filter="all" query=""
    onFilterChange={() => {}} onEdit={() => {}}/>);
  expect(listHtml.match(/aria-label="修改 /g)).toHaveLength(1);
});

it("空键分配给功能", async () => {
  // 场景：点空键后选功能，保存时组合给了那个功能
  const rows = [
    row({ app_id: "alpha", app_name: "甲软件", id: "capture", label: "截图", combo: "F9" }),
    row({ app_id: "alpha", app_name: "甲软件", id: "lock", label: "锁定", combo: "Ctrl+Alt+L" }),
  ];
  const html = renderToStaticMarkup(<HotkeyKeyboard rows={rows} query=""
    onEdit={() => {}} initialSelectedKey="F4"/>);
  expect(html).toContain("F4 空着，给哪个功能？");
  expect(html).toContain("甲软件 · 截图");

  const feature = assignableFeatures(rows).find(item => item.id === "capture")!;
  const target = targetWithCombo(feature, "F4");
  expect(target.combos).toEqual(["F4"]);
  const mockInvoke = invoke as unknown as {
    mockImplementation: (fn: (command: string, args?: unknown) => Promise<unknown>) => void;
  };
  mockInvoke.mockImplementation(async command => {
    if (command === "hotkeys_check") return [];
    if (command === "hotkeys_assign") return ["alpha"];
    throw new Error("没有预期的命令：" + command);
  });
  const result = await confirmHotkeys(target, target.combos);
  expect(invoke).toHaveBeenNthCalledWith(1, "hotkeys_check",
    { id: "alpha", key: "capture", combos: ["F4"] });
  expect(invoke).toHaveBeenNthCalledWith(2, "hotkeys_assign",
    { id: "alpha", key: "capture", combos: ["F4"], clear: [] });
  expect(result).toEqual({ restart: ["alpha"] });
});

it("搜索只压暗不隐藏占用", () => {
  // 场景：键盘图里搜索软件名，对不上的键变暗，但仍显示被谁占用
  const rows = [
    row({ app_id: "snow", app_name: "SnowShot", id: "shot", label: "截图", combo: "F9" }),
    row({ app_id: "quick", app_name: "快捷键提示", id: "panel", label: "速查面板", combo: "F3" }),
  ];
  const html = renderToStaticMarkup(<HotkeyKeyboard rows={rows} query="snow" onEdit={() => {}}/>);
  const f3 = html.match(/<button[^>]*data-key="F3"[^>]*>/)![0];
  const f9 = html.match(/<button[^>]*data-key="F9"[^>]*>/)![0];
  expect(f3).toContain("hotkey-key-dim");
  expect(f3).toContain("快捷键提示 · 速查面板");
  expect(f9).not.toContain("hotkey-key-dim");
});

it("没人用的修饰键组合也能选", () => {
  // 场景：一个快捷键都没设时，键盘图仍列出常用修饰键组合和全部空键
  const html = renderToStaticMarkup(<HotkeyKeyboard rows={[]} query="" onEdit={() => {}}/>);
  for (const label of ["单独按", "Alt+Shift", "Ctrl+Alt+Shift"]) expect(html).toContain(label);
  expect(html).toContain('data-key="K"');
});

it("只有能设多组的才给再加一组", () => {
  // 场景：能设多组的列出每一组并能再加，只能设一组的只改那一组
  const base = { app_id: "alpha", app_name: "甲软件", id: "capture", label: "截图", combos: ["F9"], slot: 0 };
  const render = (multiple: boolean) => renderToStaticMarkup(
    <HotkeyEditor target={{ ...base, multiple }} onClose={() => {}} onSaved={() => {}}/>);
  expect(render(true)).toContain("再加一组");
  expect(render(false)).not.toContain("再加一组");
  expect(render(false)).toContain('value="F9"');
});
