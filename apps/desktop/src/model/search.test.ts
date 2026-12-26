import { expect, it } from "vitest";
import { t } from "../i18n";
import { filterApps, type AppView } from "./apps";
import type { AppSettings, Setting } from "./settings";
import {
  searchLibrary, choose, changeQuery, restartPending, finishRead, planReads, refreshRead, stoppedApps, highlight, type SearchState,
} from "./search";

const snow: AppView = {
  id: "snow", name: "SnowShot", description: "截图", tags: ["Tools"], version: "1",
  source: "local", running: true, external: false, ui: false,
};
const note = { ...snow, id: "note", name: "Notes", description: "记录" };
const key = { ...snow, id: "key", name: "热键助手", description: "截图" };
const apps = [note, snow, key];
const delay: Setting = {
  id: "delay", label: "热键延时", group: "快捷方式", help: "Wait", order: 2, kind: "number",
  options: [], value: 10, is_default: false, min: 0, max: 100,
};
function settings(...items: Setting[]): AppSettings {
  return { configs: [{ id: "cfg", path: "a.json", exists: true, error: null, settings: items }],
    toggles: [], actions: [] };
}
const description = { ...delay, id: "wait", group: null, label: "Wait", help: "热键响应" };
const values = new Map([
  ["note", settings(description)],
  ["snow", settings(delay, description, { ...delay, order: 1, id: "fast", label: "快速热键", help: null })],
  ["key", settings()],
]);
const initial: SearchState = { query: "", current: "snow" };
const hot = changeQuery(initial, "热键");
function results(state = hot, data = values) {
  return searchLibrary(apps, data, state);
}

it("没有搜索词时保持原样", () => {
  // 场景：搜索框为空时无需读取设置，按原分类显示并保留选中软件
  const view = results(initial, new Map());
  expect(view.groups.map(g => g.apps.map(a => a.id))).toEqual([["note", "snow", "key"]]);
  expect(view.selected).toBe("snow");
  expect(view.kind).toBe("detail");
  expect(view.total).toBe(0);
  expect(t("search")).toBe("搜索软件");
  expect(t("none")).toBe("没有找到匹配的软件");
  expect(t("searchLibrary")).toBe("搜索软件和设置");
});

it("统计匹配的软件和设置", () => {
  // 场景：搜热键时统计命中的软件数、总项数与各软件匹配数，排除仅软件名命中者
  const view = results();
  expect([...view.counts]).toEqual([["snow", 3], ["note", 1]]);
  expect(view.summary).toBe("2 个软件 · 4 项");
  expect(view.total).toBe(4);
});

it("名字匹配排在说明匹配前面", () => {
  // 场景：名字匹配优先，同级命中保留软件列表和详情页内顺序
  expect(results().matches.map(g => [g.app.id, g.items.map(i => i.id)])).toEqual([
    ["snow", ["fast", "delay", "wait"]], ["note", ["wait"]],
  ]);
});

it("多个词全部包含才匹配", () => {
  // 场景：忽略大小写和多余空白，同一软件或设置可跨字段命中，不能跨软件名和设置名
  expect(filterApps(apps, "  TOols\tSnOW 截图 ").map(a => a.id)).toEqual(["snow"]);
  expect(filterApps(apps, "tools 不存在")).toEqual([]);
  expect(results(changeQuery(hot, " 热键  wAiT ")).total).toBe(3);
  for (const q of ["snow 热键", "快捷方式", "热键 不存在"]) {
    expect(results(changeQuery(hot, q)).total).toBe(0);
  }
});

it("只匹配软件时显示详情", () => {
  // 场景：只匹配软件时展示分组中的第一项，即使之前选中了另一匹配软件
  const view = results(changeQuery(initial, "tools"));
  expect(view.kind).toBe("detail");
  expect(view.selected).toBe("note");
  expect(view.total).toBe(0);
});

it("同时匹配时停在全部结果", () => {
  // 场景：软件与设置都有匹配时默认显示全部，点只匹配软件的条目显示详情
  const view = results();
  expect(view.kind).toBe("all");
  expect(view.groups.map(g => g.apps.map(a => a.id))).toEqual([["snow", "note", "key"]]);
  expect(results(choose(hot, "key"))).toMatchObject({ kind: "detail", selected: "key" });
});

it("没有匹配与加载中分开显示", () => {
  // 场景：未读完前即使软件名命中也不闪详情，全部读完才显示无结果
  const state = changeQuery(initial, "不存在");
  expect(results(state, new Map()).kind).toBe("loading");
  expect(results(hot, new Map([["snow", settings()]])).kind).toBe("loading");
  expect(results(state).kind).toBe("empty");
  expect(t("noSearchResults")).toBe("没有找到匹配的软件或设置");
  expect(t("loading")).toBe("正在加载…");
});

it("写入后只更新对应软件", () => {
  // 场景：合法写入后重读该软件的设置，同名设置在其他软件里保持原值
  let reads = planReads(new Map(), apps, 1);
  for (const app of apps) reads = finishRead(reads, app.id, reads.get(app.id)!, settings(delay));
  const waiting = refreshRead(reads, "snow");
  expect(waiting.get("snow")?.refreshing).toBe(true);
  expect(waiting.get("note")?.refreshing).toBeFalsy();
  expect(waiting.get("snow")?.result).toMatchObject({ configs: [{ settings: [{ value: 10 }] }] });
  const updated = finishRead(waiting, "snow", waiting.get("snow")!, settings({ ...delay, value: 60 }));
  expect(updated.get("snow")?.refreshing).toBeFalsy();
  expect(apps.map(a => updated.get(a.id)?.result)).toMatchObject([
    { configs: [{ settings: [{ value: 10 }] }] }, { configs: [{ settings: [{ value: 60 }] }] },
    { configs: [{ settings: [{ value: 10 }] }] },
  ]);
});

it("改值后不重新排序", () => {
  // 场景：改变当前值不会改变命中项或顺序，值本身也不参与搜索
  const changed = new Map(values);
  changed.set("note", settings({ ...description, value: 88 }));
  expect(results(hot, changed).matches.map(g => g.items.map(i => i.id)))
    .toEqual([["fast", "delay", "wait"], ["wait"]]);
  expect(results(changeQuery(hot, "88"), changed).total).toBe(0);
});

it("重启提示的出现与消失", () => {
  // 场景：连续写入合并提示，重启失败保留，成功或停止清除
  const once = restartPending(new Set(), "snow", "required");
  const twice = restartPending(once, "snow", "required");
  expect([...twice]).toEqual(["snow"]);
  expect([...restartPending(twice, "snow", "failed")]).toEqual(["snow"]);
  expect([...restartPending(twice, "snow", "restarted")]).toEqual([]);
  expect([...restartPending(twice, "snow", "stopped")]).toEqual([]);
});

it("点选软件只看它的匹配项", () => {
  // 场景：点软件再定时刷新仍看它的匹配项，点全部或改变搜索词恢复默认
  const picked = choose(hot, "note");
  const view = searchLibrary(apps.map(a => ({ ...a })), values, picked);
  expect(view.kind).toBe("matches");
  expect(view.matches.map(g => g.app.id)).toEqual(["note"]);
  expect(view.total).toBe(4);
  expect(results(choose(picked, null)).matches.map(g => g.app.id)).toEqual(["snow", "note"]);
  expect(results(changeQuery(picked, "Wait")).kind).toBe("all");
});

it("打开详情后能回到结果", () => {
  // 场景：打开详情保留搜索词，点击全部结果恢复所有匹配项
  const opened = choose(hot, "snow", true);
  expect(opened.query).toBe("热键");
  expect(results(opened)).toMatchObject({ kind: "detail", selected: "snow" });
  expect(results(choose(opened, null)).kind).toBe("all");
});

it("清空后选中刚才看的软件", () => {
  // 场景：清空后选中上次主动查看的软件，自动展示的详情不覆盖搜索前的选择
  const clicked = choose(choose(hot, "note"), null);
  expect(results(changeQuery(clicked, "")).selected).toBe("note");
  expect(results(changeQuery(choose(hot, "key", true), "")).selected).toBe("key");
  expect(results(changeQuery(changeQuery(initial, "tools"), "")).selected).toBe("snow");
});

it("丢弃过期读取并保留未变化的软件", () => {
  // 场景：列表增删、运行状态或版本变化时只接收最新读取，定时刷新保留已有结果
  const old = planReads(new Map(), [snow, note], 1);
  const ready = finishRead(old, "note", old.get("note")!, settings(delay));
  const changed = planReads(ready, [{ ...note }, { ...snow, running: false }, key], 1);
  expect(changed.get("note")?.result).toMatchObject({ configs: [{ settings: [{ value: 10 }] }] });
  expect(changed.get("key")?.result).toBeUndefined();
  expect(finishRead(changed, "snow", old.get("snow")!, "过期").get("snow")?.result).toBeUndefined();
  const next = planReads(changed, [note], 2);
  expect(finishRead(next, "note", changed.get("note")!, "过期").get("note")?.result)
    .toMatchObject({ configs: [{ settings: [{ value: 10 }] }] });
  expect(finishRead(next, "key", changed.get("key")!, settings()).has("key")).toBe(false);
});

it("重新读取时先保留旧结果", () => {
  // 场景：软件启停或操作完成后需要重读，读完前继续显示旧结果，不退回加载中，写入后的锁定也保留
  let reads = planReads(new Map(), [snow], 1);
  reads = finishRead(reads, "snow", reads.get("snow")!, settings(delay));
  const stopped = planReads(reads, [{ ...snow, running: false }], 1);
  expect(stopped.get("snow")).toMatchObject({ stale: true, result: { configs: [{ settings: [{ value: 10 }] }] } });
  expect(stopped.get("snow")?.refreshing).toBeFalsy();
  const done = finishRead(stopped, "snow", stopped.get("snow")!, settings({ ...delay, value: 60 }));
  expect(done.get("snow")?.stale).toBeFalsy();
  expect(done.get("snow")?.result).toMatchObject({ configs: [{ settings: [{ value: 60 }] }] });
  expect(planReads(refreshRead(reads, "snow"), [snow], 2).get("snow")?.refreshing).toBe(true);
});

it("只有从运行变为停止才清除重启提示", () => {
  // 场景：开关管着另一个进程时软件一直显示未运行，提示要保留；真正停下来才清除，列表清空重读不算停止
  const idle = { ...snow, running: false };
  expect(stoppedApps([idle], [{ ...idle }])).toEqual([]);
  expect(stoppedApps([snow, note], [idle, note])).toEqual(["snow"]);
  expect(stoppedApps([snow], [])).toEqual([]);
});

it("高亮保留原文并合并重叠片段", () => {
  // 场景：搜索词重叠或含正则符号时按字面量匹配，保留原文大小写
  expect(highlight("aBcd + e", ["bc", "cd", "+"])).toEqual([
    { text: "a", hit: false }, { text: "Bcd", hit: true }, { text: " ", hit: false },
    { text: "+", hit: true }, { text: " e", hit: false },
  ]);
});
