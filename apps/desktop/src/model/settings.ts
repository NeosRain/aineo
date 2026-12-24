export type Item = { id: string; label: string; help: string | null };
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
export type Setting = Item & Bounds & { kind: Kind; options: Choice[]; value: Value | null };
export type Config = {
  id: string; path: string; exists: boolean; error: string | null; settings: Setting[];
};
export type AppSettings = { configs: Config[]; toggles: Toggle[]; actions: Item[] };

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
