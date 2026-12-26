import { memo } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { expect, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import type { SwitchProps } from "@fluentui/react-components";
import type { Setting } from "./model/settings";
import { SettingsRow, useEditor } from "./SettingsRows";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

// 静态渲染没有 DOM，保留 Fluent 的真实输出，从控件的公开事件模拟点击。
let click: () => void;
vi.mock(import("@fluentui/react-components"), async importOriginal => {
  const fluent = await importOriginal();
  return {
    ...fluent,
    Switch: memo(function Switch(props: SwitchProps) {
      click = () => props.onChange?.({} as React.ChangeEvent<HTMLInputElement>, { checked: !props.checked });
      return <fluent.Switch {...props}/>;
    }),
  };
});

function Row({ item, terms }: { item: Setting; terms?: string[] }) {
  const editor = useEditor({ id: "demo", notify() {}, saved() {}, refresh() {}, setTakeover() {} });
  return <SettingsRow item={item} editor={editor} disabled={false} terms={terms}/>;
}

const flag: Setting = {
  id: "visible", label: "显示", help: null, group: null, kind: "bool", order: 0,
  min: null, max: null, options: [], value: true, is_default: true,
};

it("默认开的开关点一下写入关", async () => {
  // 场景：默认开启的设置显示标签，点一次写入关，已写入和未设置时都没有默认标签（issue #017）
  const html = renderToStaticMarkup(<Row item={flag}/>);
  expect(html).toMatch(/>默认<\/span>.*<input[^>]*checked/);
  expect(html).not.toContain("未设置");
  click();
  await Promise.resolve();
  expect(invoke).toHaveBeenCalledWith("set_setting", { id: "demo", key: "visible", value: false });
  const saved = { ...flag, is_default: false, value: false };
  expect(renderToStaticMarkup(<Row item={saved}/>)).not.toContain("默认");
  const empty = renderToStaticMarkup(<Row item={{ ...saved, value: null }}/>);
  expect(empty).toContain("未设置");
  expect(empty).not.toContain("默认");
});

it("搜索结果的四种设置都标出默认值", () => {
  // 场景：搜索命中布尔、数字、文本和下拉项时，控件按生效值显示并标默认（issue #017）
  const items: Setting[] = [
    flag, { ...flag, kind: "number", value: 42 }, { ...flag, kind: "text", value: "早晨" },
    { ...flag, kind: "select", value: "wifi", options: [{ value: "wifi", label: "无线" }] },
  ];
  const rows = items.map(item => renderToStaticMarkup(<Row item={item} terms={["显示"]}/>));
  for (const row of rows) expect(row).toContain(">默认</span>");
  expect(rows[0]).toMatch(/<input[^>]*checked/);
  expect(rows[1]).toContain('value="42"');
  expect(rows[2]).toContain('value="早晨"');
  expect(rows[3]).toContain("无线");
});

it("详情和搜索都用文本框显示快捷键", () => {
  // 场景：在详情和搜索结果里，多组快捷键显示为一个文本框。
  const item: Setting = { ...flag, kind: "hotkey", value: ["F9", "Ctrl+K"] };
  for (const terms of [undefined, ["显示"]]) {
    expect(renderToStaticMarkup(<Row item={item} terms={terms}/>)).toMatch(/<input[^>]*value="F9, Ctrl\+K"/);
  }
});
