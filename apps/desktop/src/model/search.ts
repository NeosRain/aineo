import { t } from "../i18n";
import {
  filterApps, groupByCategory, groupByTags, includesAll, pickSelected, searchTerms, type AppView,
} from "./apps";
import { groupSettings, type AppSettings, type SettingsCard, type Toggle } from "./settings";

export type SearchState = { query: string; current: string | null; choice?: { id: string; detail: boolean } };

export function changeQuery({ current }: SearchState, query: string): SearchState {
  return { current, query };
}

export function choose(state: SearchState, id: string | null, detail = false): SearchState {
  return { query: state.query, current: id ?? state.current, choice: id ? { id, detail } : undefined };
}

type Result = AppSettings | string;

export type Editable = Toggle | SettingsCard["settings"][number];
type Display = "all" | "matches" | "detail" | "loading" | "empty";
type Match = { app: AppView; items: Editable[]; named: boolean };

function matchSettings(apps: AppView[], data: Map<string, Result>, terms: string[]) {
  const matches: Match[] = [];
  const errors: { app: AppView; message: string }[] = [];
  for (const app of apps) {
    const result = data.get(app.id);
    if (typeof result === "string") {
      errors.push({ app, message: result });
      continue;
    }
    if (!result) continue;
    const names: Editable[] = [];
    const descriptions: Editable[] = [];
    for (const card of groupSettings(result).cards) {
      for (const item of [...card.toggles, ...card.settings]) {
        if (includesAll(terms, item.label)) names.push(item);
        else if (includesAll(terms, item.label, item.help ?? "")) descriptions.push(item);
      }
    }
    if (names.length || descriptions.length) {
      matches.push({ app, items: names.concat(descriptions), named: names.length > 0 });
    }
  }
  matches.sort((a, b) => Number(b.named) - Number(a.named));
  return { matches, errors };
}

export function searchLibrary(apps: AppView[], data: Map<string, Result>, state: SearchState,
  categories: string[] = [], byTags = false) {
  const { query, current, choice } = state;
  const terms = searchTerms(query);
  const filtered = filterApps(apps, query);
  const loading = terms.length > 0 && apps.some(app => !data.has(app.id));
  const { matches, errors } = matchSettings(terms.length && !loading ? apps : [], data, terms);
  const counts = new Map(matches.map(({ app, items }) => [app.id, items.length]));
  const total = matches.reduce((sum, group) => sum + group.items.length, 0);
  const summary = t("searchSummary").replace("{apps}", String(counts.size)).replace("{n}", String(total));
  const groups = total
    ? [{ tag: "", apps: [...matches.map(g => g.app), ...filtered.filter(app => !counts.has(app.id))] }]
    : byTags ? groupByTags(filtered) : groupByCategory(filtered, categories);
  const visible = groups.flatMap(group => group.apps);
  // 只有用户主动点选才修改 current，自动显示的首项不影响清空后的选择。
  const picked = choice && (visible.some(a => a.id === choice.id)
    || (choice.detail && errors.some(e => e.app.id === choice.id))) ? choice.id : null;
  const selected = !terms.length ? pickSelected(visible, current) : picked ?? (total ? null : pickSelected(visible, null));
  let kind: Display;
  if (loading) kind = "loading";
  else if (selected) kind = counts.has(selected) && !choice?.detail ? "matches" : "detail";
  else kind = total ? "all" : "empty";
  return {
    groups, selected, kind, total, counts, summary, terms, errors,
    matches: kind === "matches" ? matches.filter(g => g.app.id === selected) : matches,
  };
}

export type Read = { revision: number; running: boolean; result?: Result; refreshing?: boolean; stale?: boolean };
export type Reads = Map<string, Read>;

// 同一个请求在普通列表刷新时保留对象身份。删除后重加、状态变化都会产生新的请求。
// 重读期间继续显示旧结果，否则任一软件启停都会重建整个结果区，丢掉正在输入的内容。
export function planReads(previous: Reads, apps: AppView[], revision: number): Reads {
  const next: Reads = new Map();
  let changed = apps.length !== previous.size;
  for (const { id, running } of apps) {
    const old = previous.get(id);
    if (old?.revision === revision && old.running === running) next.set(id, old);
    else {
      next.set(id, old?.result === undefined ? { revision, running }
        : { revision, running, result: old.result, refreshing: old.refreshing, stale: true });
      changed = true;
    }
  }
  return changed ? next : previous;
}

// 写后重读保留当前行，避免其它软件的输入框失焦。
export function refreshRead(reads: Reads, id: string): Reads {
  const request = reads.get(id);
  return request ? new Map(reads).set(id, { ...request, refreshing: true }) : reads;
}

export function finishRead(reads: Reads, id: string, request: Read, result: Result): Reads {
  if (reads.get(id) !== request) return reads;
  return new Map(reads).set(id, { revision: request.revision, running: request.running, result });
}

// 开关可以管另一个进程，软件本身一直未运行时也可能需要重启，所以只认从运行到停止的变化。
export function stoppedApps(previous: AppView[], apps: AppView[]) {
  const running = new Set(previous.filter(app => app.running).map(app => app.id));
  return apps.filter(app => !app.running && running.has(app.id)).map(app => app.id);
}

export function restartPending(pending: Set<string>, id: string,
  event: "required" | "restarted" | "failed" | "stopped") {
  if (event === "failed") return pending;
  const next = new Set(pending);
  if (event === "required") next.add(id);
  else next.delete(id);
  return next;
}

export function highlight(text: string, terms: string[]) {
  const lower = text.toLowerCase();
  const hits = new Uint8Array(lower.length);
  for (const term of terms) {
    if (!term) continue;
    for (let i = lower.indexOf(term); i >= 0; i = lower.indexOf(term, i + 1)) {
      hits.fill(1, i, i + term.length);
    }
  }
  const parts: { text: string; hit: boolean }[] = [];
  let offset = 0;
  for (const char of text) {
    const end = offset + char.toLowerCase().length;
    const hit = hits.subarray(offset, end).includes(1);
    const last = parts.at(-1);
    if (last?.hit === hit) last.text += char;
    else parts.push({ text: char, hit });
    offset = end;
  }
  return parts;
}
