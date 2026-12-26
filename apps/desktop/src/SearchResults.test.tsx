import { renderToStaticMarkup } from "react-dom/server";
import { expect, it } from "vitest";
import type { AppView } from "./model/apps";
import { searchLibrary } from "./model/search";
import type { AppSettings, Takeover } from "./model/settings";
import { SearchResults } from "./SearchResults";

const first: AppView = {
  id: "one", name: "甲软件", version: "1", description: "", tags: [], source: "local",
  running: true, external: false, ui: false,
};
const second = { ...first, id: "two", name: "乙软件" };
const data: AppSettings = {
  toggles: [{ id: "start", label: "启用热键", help: null, group: "快捷方式", state: "mixed",
    parts: [{ error: "自启状态未知" }] }],
  configs: [{ id: "a", path: "a.json", exists: true, error: null, settings: [
    { id: "text", label: "<热键>", kind: "text", help: "输入热键", group: "快捷方式", value: "Alt",
      order: 1, is_default: false, min: null, max: null, options: [] },
    { id: "other", label: "模式", kind: "select", help: null, group: "热键", value: 1,
      order: 2, is_default: false, min: null, max: null, options: [{ label: "热键选项", value: 1 }] },
  ] }],
  actions: [{ id: "action", label: "热键操作", help: null, group: null }],
};

function render(query: string, one: AppSettings | string = data, takeover?: Takeover) {
  const values = new Map<string, AppSettings | string>([["one", one], ["two", data]]);
  const view = searchLibrary([first, second], values, { query, current: null });
  const html = renderToStaticMarkup(<SearchResults view={view} takeover={takeover}
    setTakeover={() => {}} open={() => {}} notify={() => {}} busy={{}} restart={async () => true}
    pending={new Set(["one"])}/>);
  return { html, view };
}

it("结果列出设置和开关并高亮", () => {
  // 场景：搜索结果渲染设置项、开关、分组和高亮文本，忽略操作和选项，保留分项错误
  const { html, view } = render("热键");
  expect(view.total).toBe(4);
  expect(html).toContain("启用<mark>热键</mark>");
  expect(html).toContain("&lt;<mark>热键</mark>&gt;");
  expect(html).toContain("输入<mark>热键</mark>");
  expect(html).toContain("快捷方式");
  expect(html).toContain('value="Alt"');
  expect(html).toContain("部分开启");
  expect(html).toContain("自启状态未知");
  expect(html).toContain("打开 ›");
  expect(html).not.toContain("热键操作");
  expect(html).not.toContain("热键选项");
  expect(html.match(/重启后生效/g)).toHaveLength(1);
  expect(html.match(/>重启</g)).toHaveLength(1);
  expect(html).not.toContain("<dialog");
});

it("接管提示显示在对应开关下", () => {
  // 场景：两个软件有同名开关时，只在要求接管的那一行下显示提示和按钮
  const { html } = render("热键", data, { id: "two", key: "start", message: "需要授权" });
  const [before, after] = html.split("乙软件");
  expect(before).not.toContain("需要授权");
  expect(before).not.toContain("接管自启");
  expect(after).toMatch(/启用<mark>热键<\/mark>.*需要授权.*<button[^>]*>接管自启<\/button>.*输入<mark>/s);
});

it("读取失败只影响自己", () => {
  // 场景：首个软件读取失败时排到最后，不计数，无匹配时仍显示原因
  const { html, view } = render("热键", "配置不可读");
  expect(view.summary).toBe("1 个软件 · 2 项");
  expect(html).toMatch(/乙软件.*启用<mark>热键.*甲软件.*配置不可读/s);
  const empty = render("不存在", "配置不可读");
  expect(empty.view.total).toBe(0);
  expect(empty.html).toContain("没有找到匹配的软件或设置");
  expect(empty.html).toContain("配置不可读");
});

it("配置文件读取错误只禁用对应设置", () => {
  // 场景：一个配置文件损坏，结果展示原因并阻止写入，其他软件同名设置仍可编辑
  const broken = { ...data, configs: [{ ...data.configs[0], error: "a.json 格式错误" }] };
  const [one, two] = render("输入", broken).html.split("乙软件");
  expect(one).toContain("a.json 格式错误");
  expect(one).toMatch(/<input[^>]*disabled/);
  expect(two).not.toContain("disabled");
});
