import { t, type MessageKey } from "../i18n";

export interface AppView {
  id: string;
  name: string;
  description: string;
  version: string;
  source: "local" | "copy" | "github-release" | "git";
  category?: string | null;
  ui: boolean;
  homepage?: string | null;
  tags: string[];
  running: boolean;
  external: boolean;
}

export function iconButtonProps(key: MessageKey) {
  const name = t(key);
  return { title: name, "aria-label": name };
}

export function pickSelected(apps: AppView[], current: string | null): string | null {
  return apps.some(app => app.id === current) ? current : apps[0]?.id ?? null;
}

export function statusLabel(app: AppView) {
  if (!app.running) return t("stopped");
  return t("running") + (app.external ? t("external") : "");
}

export function listStatus(app: AppView) {
  return app.running ? statusLabel(app) : sourceLabel(app.source) + " · " + statusLabel(app);
}

export function groupByCategory(apps: AppView[], categories: string[]) {
  const groups = new Map(categories.map(name => [name, [] as AppView[]]));
  const other: AppView[] = [];
  for (const app of apps) (groups.get(app.category ?? "") ?? other).push(app);
  const result = Array.from(groups, ([tag, apps]) => ({ tag, apps })).filter(group => group.apps.length);
  if (other.length) result.push({ tag: t("uncategorized"), apps: other });
  return result;
}

export function groupByTags(apps: AppView[]) {
  const groups = new Map<string, AppView[]>();
  const last = t("uncategorized");
  for (const app of apps) {
    const tags = new Set(app.tags.filter(Boolean));
    if (!tags.size) tags.add(last);
    for (const tag of tags) {
      if (!groups.has(tag)) groups.set(tag, []);
      groups.get(tag)!.push(app);
    }
  }
  const result = Array.from(groups, ([tag, apps]) => ({ tag, apps }));
  return result.sort((a, b) => Number(a.tag === last) - Number(b.tag === last));
}

export function searchTerms(query: string) {
  return query.toLowerCase().split(/\s+/).filter(Boolean);
}

export function includesAll(terms: string[], ...fields: string[]) {
  const values = fields.map(field => field.toLowerCase());
  return terms.every(term => values.some(value => value.includes(term)));
}

export function filterApps(apps: AppView[], query: string) {
  const terms = searchTerms(query);
  return apps.filter(app =>
    includesAll(terms, app.name, app.id, app.description, app.category ?? "", ...app.tags)
  );
}

const colors = [
  "#0078d4", "#a426cb", "#008576", "#d83b01", "#5744d6", "#087dba",
  "#11832b", "#c23378", "#b34427", "#4759bd", "#007a83",
];

export function iconColor(id: string) {
  let hash = 0;
  for (const ch of id) hash = (hash * 31 + ch.charCodeAt(0)) >>> 0;
  return colors[hash % colors.length];
}

export function sourceLabel(source: AppView["source"]) {
  return t(source);
}

export function homepageLabel(homepage?: string | null) {
  if (!homepage) return null;
  const url = URL.parse(homepage);
  return url?.hostname === "github.com" ? "GitHub" : t("homepage");
}
