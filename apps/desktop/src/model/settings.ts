import { t } from "../i18n";

export type Item = { group: string | null; id: string; label: string; help: string | null };
export type Toggle = Item & {
  state: "on" | "off" | "mixed";
  parts: { error: string | null }[];
};

export function toggleState(state: Toggle["state"]) {
  return { checked: state === "on", mixed: state === "mixed" };
}

type Kind = "bool" | "number" | "select" | "text";
export type Value = boolean | number | string;
type Choice = { value: Value; label: string };
type Bounds = { min: number | null; max: number | null };
export type Setting = Item & Bounds & { order: number; kind: Kind; options: Choice[]; value: Value | null };
export type Config = {
  id: string; path: string; exists: boolean; error: string | null; settings: Setting[];
};
export type AppSettings = { configs: Config[]; toggles: Toggle[]; actions: Item[] };

export type SettingsCard = {
  group: string | null;
  toggles: Toggle[];
  settings: (Setting & { configError?: string | null })[];
  actions: Item[];
  errors: string[];
};

export function groupSettings(view: AppSettings) {
  const groups = new Map<string | null, SettingsCard>();
  function card(group: string | null) {
    let entry = groups.get(group);
    if (!entry) {
      entry = { group, toggles: [], settings: [], actions: [], errors: [] };
      groups.set(group, entry);
    }
    return entry;
  }
  const plain = card(null);
  for (const toggle of view.toggles) card(toggle.group).toggles.push(toggle);
  const settings = view.configs.flatMap(c => c.settings.map(s => ({ ...s, configError: c.error })));
  settings.sort((a, b) => a.order - b.order);
  for (const setting of settings) {
    const entry = card(setting.group);
    entry.settings.push(setting);
    const error = setting.configError;
    if (error && !entry.errors.includes(error)) entry.errors.push(error);
  }
  const actions: Item[] = [];
  for (const action of view.actions) {
    if (action.group === null) actions.push(action);
    else card(action.group).actions.push(action);
  }
  if (!plain.toggles.length && !plain.settings.length) groups.delete(null);
  return { actions, cards: [...groups.values()] };
}

export function groupSummary({ toggles, settings, actions }: SettingsCard) {
  const bools = settings.filter(s => s.kind === "bool");
  const total = toggles.length + bools.length;
  const on = toggles.filter(toggle => toggle.state === "on").length + bools.filter(s => s.value === true).length;
  const parts = [];
  if (total === 1) parts.push(t(on ? "groupOn" : "groupOff"));
  else if (total > 1) {
    const key = on === total ? "groupAllOn" : on === 0 ? "groupAllOff" : "groupSomeOn";
    parts.push(t(key).replace("{on}", String(on)).replace("{n}", String(total)));
  }
  const count = settings.length - bools.length;
  if (count) parts.push(t("groupSettings").replace("{n}", String(count)));
  if (actions.length) parts.push(t("groupActions").replace("{n}", String(actions.length)));
  return parts.join(" · ");
}

export type Expansion = Record<string, boolean>;

export function isExpanded(key: string, cardKeys: string[], saved: Expansion, forced = false) {
  if (forced) return true;
  if (typeof saved[key] === "boolean") return saved[key];
  return key === (cardKeys[0] ?? "more");
}

export function displayValue(kind: Kind, value: Value | null, options: Choice[] = []) {
  if (kind === "bool") return value === true;
  if (kind === "select") return options.find(option => option.value === value)?.label ?? "";
  return String(value ?? "");
}

export function parseValue(
  kind: Kind, input: string | boolean, options: Choice[] = [], { min, max }: Partial<Bounds> = {},
) {
  if (kind === "bool") return typeof input === "boolean" ? input : undefined;
  if (typeof input !== "string") return undefined;
  if (kind === "text") return input;
  // 下拉列表以索引作为标识，避免数字和同名字符串混淆。
  if (kind === "select") return options.find((_, i) => String(i) === input)?.value;
  const text = input.trim();
  const value = Number(text);
  if ((min != null && value < min) || (max != null && value > max)) return undefined;
  return text && !/^0[xbo]/i.test(text) && Number.isFinite(value) ? value : undefined;
}

export type SetOutcome = { needs_restart: boolean };

export function shouldRestart(result: SetOutcome) {
  return result.needs_restart;
}

export function sections(view: {
  configs: { settings: unknown[] }[]; toggles: unknown[]; actions: unknown[];
}) {
  const shown = [];
  if (view.toggles.length) shown.push("toggles");
  if (view.configs.some(config => config.settings.length)) shown.push("settings");
  if (view.configs.length) shown.push("configs");
  if (view.actions.length) shown.push("actions");
  return shown;
}

export function validBackupKeep(value: number) {
  return Number.isInteger(value) && value >= 1 && value <= 100;
}

export type Takeover = { id: string; key: string; message: string };
export function takeoverMessage(error: unknown) {
  if (error && typeof error === "object" && "kind" in error && error.kind === "NeedsTakeover"
    && "message" in error && typeof error.message === "string") return error.message;
}
