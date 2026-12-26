import { t, type MessageKey } from "../i18n";

export type HotkeySource = "managed" | "fixed" | "external" | "system";

export type HotkeyRow = {
  app_id: string;
  app_name: string;
  id: string;
  label: string;
  group: string | null;
  combo: string | null;
  source: HotkeySource;
  editable: boolean;
  enabled: boolean;
  owners: string[];
  conflict: boolean;
  error: string | null;
  candidates: string[];
  certain: boolean;
  multiple: boolean;
};

export type HotkeyOverview = {
  rows: HotkeyRow[];
  errors: { folder: string; reason: string }[];
};

export type HotkeyFilter = "all" | "conflict" | "editable" | "external" | "unset";
export type HotkeyView = "list" | "keyboard";

export const HOTKEY_FILTERS: readonly HotkeyFilter[] = [
  "all", "conflict", "editable", "external", "unset",
];

export function filterLabel(filter: HotkeyFilter): string {
  const keys: Record<HotkeyFilter, MessageKey> = {
    all: "hotkeyFilterAll",
    conflict: "hotkeyFilterConflict",
    editable: "hotkeyFilterEditable",
    external: "hotkeyFilterExternal",
    unset: "hotkeyFilterUnset",
  };
  return t(keys[filter]);
}

function joinOr(names: string[]): string {
  if (names.length <= 1) return names[0] ?? "";
  return names.slice(0, -1).join(t("hotkeyOwnerSep")) + t("hotkeyOwnerOr") + names[names.length - 1];
}

export function ownerText(row: HotkeyRow): string {
  const names = row.candidates;
  if (!names.length) return t("hotkeyOwnerUnknown");
  if (row.certain) return names.join(t("hotkeyOwnerSep"));
  return t("hotkeyOwnerPossible").replace("{names}", joinOr(names));
}

export function ownerHint(row: HotkeyRow): string {
  if (row.source !== "external" || row.candidates.length) return "";
  return t("hotkeyOwnerHint");
}

export function appLabel(row: HotkeyRow): string {
  return row.app_name || ownerText(row);
}

export function rowDisplayLabel(row: HotkeyRow): string {
  if (row.label) return row.label;
  if (row.source === "external") return ownerText(row);
  return row.id || t("hotkeyUnset");
}

export function statusText(row: HotkeyRow): string {
  if (row.conflict) return t("hotkeyStatusConflict");
  if (row.combo === null) return t("hotkeyUnset");
  if (!row.enabled) return t("hotkeyStatusDisabled");
  if (row.source === "external") return t("hotkeyStatusExternal");
  if (row.source === "fixed" || row.source === "system" || !row.editable) return t("hotkeyStatusFixed");
  return "";
}

export function comboKey(value: string): string {
  return value.toLowerCase().replace(/[\s+]/g, "");
}

function rowMatchesTerm(row: HotkeyRow, term: string): boolean {
  const lower = term.toLowerCase();
  const fields = [
    row.app_name, row.label,
    ...(row.source === "external" ? row.candidates : []),
  ];
  if (fields.some(field => field.toLowerCase().includes(lower))) return true;
  if (!row.combo) return false;
  if (row.combo.toLowerCase().includes(lower)) return true;
  const compact = comboKey(term);
  return compact.length > 0 && comboKey(row.combo).includes(compact);
}

export function searchRows(rows: HotkeyRow[], query: string): HotkeyRow[] {
  const terms = query.toLowerCase().split(/\s+/).filter(term => term.length > 0);
  if (!terms.length) return rows;
  return rows.filter(row => terms.every(term =>
    comboKey(term).length === 0 || rowMatchesTerm(row, term)));
}

export function sortRows(rows: HotkeyRow[]): HotkeyRow[] {
  return rows
    .map((row, index) => ({ row, index }))
    .sort((a, b) => {
      const conflictA = a.row.conflict ? 1 : 0;
      const conflictB = b.row.conflict ? 1 : 0;
      if (conflictA !== conflictB) return conflictB - conflictA;
      if (a.row.conflict) {
        const comboA = a.row.combo ?? "";
        const comboB = b.row.combo ?? "";
        if (comboA !== comboB) return comboA.localeCompare(comboB);
      }
      return a.index - b.index;
    })
    .map(item => item.row);
}

export function filterRows(rows: HotkeyRow[], filter: HotkeyFilter): HotkeyRow[] {
  switch (filter) {
    case "all":
      return rows.filter(row => row.combo !== null);
    case "conflict":
      return rows.filter(row => row.conflict);
    case "editable":
      return rows.filter(row => row.editable && row.combo !== null);
    case "external":
      return rows.filter(row => row.source === "external");
    case "unset":
      return rows.filter(row => row.combo === null);
  }
}

export type HotkeyCounts = Record<HotkeyFilter, number>;

export function filterCounts(rows: HotkeyRow[]): HotkeyCounts {
  const conflictCombos = new Set(rows.filter(row => row.conflict).map(row => row.combo ?? ""));
  return {
    all: rows.filter(row => row.combo !== null).length,
    conflict: conflictCombos.size,
    editable: rows.filter(row => row.editable && row.combo !== null).length,
    external: rows.filter(row => row.source === "external").length,
    unset: rows.filter(row => row.combo === null).length,
  };
}

export type ModifierState = {
  ctrl: boolean;
  alt: boolean;
  shift: boolean;
  win: boolean;
};

export type ParsedCombo = ModifierState & { key: string };

export function parseModifiers(text: string): ModifierState {
  const state: ModifierState = { ctrl: false, alt: false, shift: false, win: false };
  if (!text) return state;
  for (const raw of text.split("+")) {
    const lower = raw.trim().toLowerCase();
    if (lower === "ctrl" || lower === "control") state.ctrl = true;
    else if (lower === "alt") state.alt = true;
    else if (lower === "shift") state.shift = true;
    else if (lower === "win" || lower === "windows" || lower === "super" || lower === "meta") state.win = true;
  }
  return state;
}

export function modifiersString(state: ModifierState): string {
  const parts: string[] = [];
  if (state.ctrl) parts.push("Ctrl");
  if (state.alt) parts.push("Alt");
  if (state.shift) parts.push("Shift");
  if (state.win) parts.push("Win");
  return parts.join("+");
}

export function parseCombo(combo: string): ParsedCombo | null {
  const trimmed = combo.trim();
  if (!trimmed) return null;
  const result: ParsedCombo = { ctrl: false, alt: false, shift: false, win: false, key: "" };
  for (const raw of trimmed.split("+")) {
    const part = raw.trim();
    if (!part) return null;
    const lower = part.toLowerCase();
    if (lower === "ctrl" || lower === "control") result.ctrl = true;
    else if (lower === "alt") result.alt = true;
    else if (lower === "shift") result.shift = true;
    else if (lower === "win" || lower === "windows" || lower === "super" || lower === "meta") result.win = true;
    else if (result.key) return null;
    else result.key = part;
  }
  return result.key ? result : null;
}

const KEY_ALIASES: Record<string, string> = {
  escape: "Esc", esc: "Esc", tab: "Tab", enter: "Enter", return: "Enter",
  space: "Space", spacebar: "Space", backspace: "Backspace", back: "Backspace", bk: "Backspace",
  delete: "Delete", del: "Delete", insert: "Insert", ins: "Insert",
  home: "Home", end: "End", pageup: "PageUp", pgup: "PageUp",
  pagedown: "PageDown", pgdn: "PageDown", up: "Up", arrowup: "Up",
  down: "Down", arrowdown: "Down", left: "Left", arrowleft: "Left",
  right: "Right", arrowright: "Right", capslock: "CapsLock", caps: "CapsLock",
  printscreen: "PrintScreen", prtsc: "PrintScreen", prtscn: "PrintScreen", print: "PrintScreen",
  pause: "Pause", break: "Pause", numlock: "NumLock", scrolllock: "ScrollLock", scroll: "ScrollLock",
  help: "Help", semicolon: "Semicolon", ";": "Semicolon", equal: "Equal", "=": "Equal", "+": "Equal",
  comma: "Comma", ",": "Comma", minus: "Minus", "-": "Minus", period: "Period", dot: "Period",
  ".": "Period", slash: "Slash", "/": "Slash", backquote: "Backquote", "`": "Backquote",
  tilde: "Backquote", grave: "Backquote", bracketleft: "BracketLeft", "[": "BracketLeft",
  openbracket: "BracketLeft", lbracket: "BracketLeft", backslash: "Backslash", "\\": "Backslash",
  bracketright: "BracketRight", "]": "BracketRight", closebracket: "BracketRight",
  rbracket: "BracketRight", quote: "Quote", "'": "Quote",
  numpadmultiply: "NumpadMultiply", "numpad*": "NumpadMultiply", multiply: "NumpadMultiply",
  numpadadd: "NumpadAdd", "numpad+": "NumpadAdd", add: "NumpadAdd",
  numpadseparator: "NumpadSeparator", numpadsubtract: "NumpadSubtract", "numpad-": "NumpadSubtract",
  subtract: "NumpadSubtract", numpaddecimal: "NumpadDecimal", "numpad.": "NumpadDecimal",
  decimal: "NumpadDecimal", numpaddivide: "NumpadDivide", "numpad/": "NumpadDivide",
  divide: "NumpadDivide",
  volumemute: "VolumeMute", mute: "VolumeMute", volumedown: "VolumeDown", voldown: "VolumeDown",
  volumeup: "VolumeUp", volup: "VolumeUp",
  audiovolumeup: "VolumeUp", audiovolumedown: "VolumeDown", audiovolumemute: "VolumeMute",
  medianexttrack: "MediaNextTrack", medianext: "MediaNextTrack", nexttrack: "MediaNextTrack",
  mediatracknext: "MediaNextTrack", mediaprevtrack: "MediaPrevTrack", mediaprev: "MediaPrevTrack",
  prevtrack: "MediaPrevTrack", previous: "MediaPrevTrack", mediatrackprevious: "MediaPrevTrack",
  mediastop: "MediaStop", mediaplaypause: "MediaPlayPause", playpause: "MediaPlayPause",
  launchmail: "LaunchMail", launchmediaselect: "LaunchMediaSelect", launchapp1: "LaunchApp1",
  launchapp2: "LaunchApp2", browserback: "BrowserBack", browserforward: "BrowserForward",
  browserrefresh: "BrowserRefresh", refresh: "BrowserRefresh", browserstop: "BrowserStop",
  browsersearch: "BrowserSearch", browserfavorites: "BrowserFavorites", favorites: "BrowserFavorites",
  browserhome: "BrowserHome",
};

const CODE_KEYS: Record<string, string> = {
  Backquote: "Backquote", Minus: "Minus", Equal: "Equal", BracketLeft: "BracketLeft",
  BracketRight: "BracketRight", Backslash: "Backslash", Semicolon: "Semicolon", Quote: "Quote",
  Comma: "Comma", Period: "Period", Slash: "Slash", Space: "Space", Escape: "Esc", Tab: "Tab",
  Enter: "Enter", Backspace: "Backspace", Delete: "Delete", Insert: "Insert", Home: "Home",
  End: "End", PageUp: "PageUp", PageDown: "PageDown", ArrowUp: "Up", ArrowDown: "Down",
  ArrowLeft: "Left", ArrowRight: "Right", CapsLock: "CapsLock", PrintScreen: "PrintScreen",
  Pause: "Pause", NumpadMultiply: "NumpadMultiply", NumpadAdd: "NumpadAdd",
  NumpadSubtract: "NumpadSubtract", NumpadDecimal: "NumpadDecimal", NumpadDivide: "NumpadDivide",
};

function keyFromCode(code: string): string | null {
  const letter = /^Key([A-Z])$/.exec(code);
  if (letter) return letter[1];
  const digit = /^Digit([0-9])$/.exec(code);
  if (digit) return digit[1];
  const numpad = /^Numpad([0-9])$/.exec(code);
  if (numpad) return numpad[0];
  if (/^F([1-9]|1[0-9]|2[0-4])$/.test(code)) return code;
  return CODE_KEYS[code] ?? null;
}

export function canonicalKey(raw: string, code?: string): string | null {
  if (code) {
    const fromCode = keyFromCode(code);
    if (fromCode) return fromCode;
  }
  if (raw === " " || raw.toLowerCase() === "spacebar") return "Space";
  const text = raw.trim();
  if (!text) return null;
  const lower = text.toLowerCase();
  if (["control", "ctrl", "alt", "shift", "meta", "os", "altgraph", "super", "hyper"].includes(lower)) {
    return null;
  }
  if (text.length === 1) {
    const upper = text.toUpperCase();
    if (/^[A-Z0-9]$/.test(upper)) return upper;
  }
  if (/^f([1-9]|1[0-9]|2[0-4])$/i.test(text)) return text.toUpperCase();
  const numpad = /^(?:numpad|num|kp)([0-9])$/i.exec(text);
  if (numpad) return `Numpad${numpad[1]}`;
  return KEY_ALIASES[lower] ?? null;
}

export function formatCombo(modifiers: ModifierState, key: string): string | null {
  const name = canonicalKey(key);
  if (!name) return null;
  const prefix = modifiersString(modifiers);
  return prefix ? `${prefix}+${name}` : name;
}

export type KeyEventLike = {
  key: string;
  code?: string;
  ctrlKey?: boolean;
  altKey?: boolean;
  shiftKey?: boolean;
  metaKey?: boolean;
};

export function comboFromKeyEvent(event: KeyEventLike): string | null {
  const key = canonicalKey(event.key, event.code);
  if (!key) return null;
  return formatCombo({
    ctrl: event.ctrlKey === true,
    alt: event.altKey === true,
    shift: event.shiftKey === true,
    win: event.metaKey === true,
  }, key);
}

export function comboParts(combo: string): string[] {
  return combo.split("+").map(part => part.trim()).filter(Boolean);
}

export function comboModifiers(combo: string | null): string {
  if (!combo) return "";
  const parsed = parseCombo(combo);
  return parsed ? modifiersString(parsed) : "";
}

export function comboFor(modifiers: string, key: string): string {
  return formatCombo(parseModifiers(modifiers), key) ?? key;
}

const LETTER_KEYS = "ABCDEFGHIJKLMNOPQRSTUVWXYZ".split("");
const DIGIT_KEYS = "0123456789".split("");
const FUNCTION_KEYS = Array.from({ length: 24 }, (_, i) => `F${i + 1}`);
const NUMPAD_KEYS = Array.from({ length: 10 }, (_, i) => `Numpad${i}`);

export const KEY_OPTIONS: readonly string[] = [
  ...LETTER_KEYS, ...DIGIT_KEYS, ...FUNCTION_KEYS, ...NUMPAD_KEYS,
  "Esc", "Tab", "Enter", "Space", "Backspace", "Delete", "Insert", "Home", "End",
  "PageUp", "PageDown", "Up", "Down", "Left", "Right", "CapsLock", "PrintScreen",
  "Pause", "NumLock", "ScrollLock", "Semicolon", "Equal", "Comma", "Minus", "Period",
  "Slash", "Backquote", "BracketLeft", "Backslash", "BracketRight", "Quote",
  "NumpadMultiply", "NumpadAdd", "NumpadSeparator", "NumpadSubtract", "NumpadDecimal",
  "NumpadDivide", "Help", "VolumeMute", "VolumeDown", "VolumeUp", "MediaNextTrack",
  "MediaPrevTrack", "MediaStop", "MediaPlayPause", "LaunchMail", "LaunchMediaSelect",
  "LaunchApp1", "LaunchApp2", "BrowserBack", "BrowserForward", "BrowserRefresh",
  "BrowserStop", "BrowserSearch", "BrowserFavorites", "BrowserHome",
];

const SPECIAL_KEY_LABELS: Record<string, MessageKey> = {
  Space: "hotkeyKeySpace",
  CapsLock: "hotkeyKeyCapsLock",
  Enter: "hotkeyKeyEnter",
  Backspace: "hotkeyKeyBackspace",
};

const KEY_SYMBOLS: Record<string, string> = {
  Backquote: "`", Minus: "-", Equal: "=", BracketLeft: "[", BracketRight: "]",
  Backslash: "\\", Semicolon: ";", Quote: "'", Comma: ",", Period: ".", Slash: "/",
};

export function keyLabel(key: string): string {
  const special = SPECIAL_KEY_LABELS[key];
  if (special) return t(special);
  return KEY_SYMBOLS[key] ?? key;
}

export type KeyboardKeyDef = {
  key: string;
  label: string;
  width?: number;
  gap?: boolean;
};

function keyDef(key: string, width = 1): KeyboardKeyDef {
  return { key, label: keyLabel(key), width };
}

export const KEYBOARD_ROWS: readonly (readonly KeyboardKeyDef[])[] = [
  [keyDef("Esc"), ...Array.from({ length: 12 }, (_, i) => keyDef(`F${i + 1}`))],
  [keyDef("Backquote"), ..."1234567890".split("").map(key => keyDef(key)), keyDef("Minus"), keyDef("Equal"), keyDef("Backspace", 1.9)],
  [keyDef("Tab", 1.4), ..."QWERTYUIOP".split("").map(key => keyDef(key)), keyDef("BracketLeft"), keyDef("BracketRight"), keyDef("Backslash")],
  [keyDef("CapsLock", 1.8), ..."ASDFGHJKL".split("").map(key => keyDef(key)), keyDef("Semicolon"), keyDef("Quote"), keyDef("Enter", 2.2)],
  [keyDef("Shift", 2.4), ..."ZXCVBNM".split("").map(key => keyDef(key)), keyDef("Comma"), keyDef("Period"), keyDef("Slash"), keyDef("Shift", 2.4)],
  [keyDef("Ctrl", 1.2), keyDef("Win", 1.2), keyDef("Alt", 1.2), keyDef("Space", 6), keyDef("Alt", 1.2), keyDef("Ctrl", 1.2)],
];

const LAYOUT_KEY_SET = new Set(KEYBOARD_ROWS.flatMap(row => row.map(def => def.key)));

const MODIFIER_ORDER = [
  "", "Ctrl", "Alt", "Shift", "Win",
  "Ctrl+Alt", "Ctrl+Shift", "Ctrl+Win", "Alt+Shift", "Alt+Win", "Shift+Win",
  "Ctrl+Alt+Shift", "Ctrl+Alt+Win", "Ctrl+Shift+Win", "Alt+Shift+Win",
  "Ctrl+Alt+Shift+Win",
];

export type KeyboardGroup = {
  modifiers: string;
  label: string;
  count: number;
};

const COMMON_MODIFIERS = [
  "", "Ctrl", "Alt", "Shift", "Ctrl+Alt", "Ctrl+Shift", "Alt+Shift", "Ctrl+Alt+Shift",
];

// 常用的修饰键组合始终列出，没人用的也要能选到，才找得到空键。
export function keyboardGroups(rows: HotkeyRow[], counted = rows): KeyboardGroup[] {
  const groups = new Map(COMMON_MODIFIERS.map(item => [item, new Set<string>()]));
  for (const row of rows) {
    if (row.combo) {
      const modifiers = comboModifiers(row.combo);
      if (!groups.has(modifiers)) groups.set(modifiers, new Set());
    }
  }
  for (const row of counted) {
    if (row.combo) groups.get(comboModifiers(row.combo))?.add(row.combo);
  }
  return [...groups.entries()]
    .sort(([left], [right]) => MODIFIER_ORDER.indexOf(left) - MODIFIER_ORDER.indexOf(right))
    .map(([modifiers, combos]) => ({
      modifiers,
      label: modifiers || t("hotkeySingleKey"),
      count: combos.size,
    }));
}

export type KeyboardKeyView = KeyboardKeyDef & { entries: HotkeyRow[] };
export type KeyboardOtherView = { key: string; combo: string; rows: HotkeyRow[] };
export type KeyboardModel = {
  rows: KeyboardKeyView[][];
  others: KeyboardOtherView[];
};

export function keyboardModel(rows: HotkeyRow[], modifiers: string): KeyboardModel {
  const byKey = new Map<string, HotkeyRow[]>();
  const others = new Map<string, HotkeyRow[]>();
  for (const row of rows) {
    if (!row.combo) continue;
    const parsed = parseCombo(row.combo);
    if (!parsed) continue;
    if (modifiersString(parsed) !== modifiers) continue;
    if (LAYOUT_KEY_SET.has(parsed.key)) {
      const list = byKey.get(parsed.key) ?? [];
      list.push(row);
      byKey.set(parsed.key, list);
    } else {
      const list = others.get(row.combo) ?? [];
      list.push(row);
      others.set(row.combo, list);
    }
  }
  return {
    rows: KEYBOARD_ROWS.map(row =>
      row.map(def => ({ ...def, entries: byKey.get(def.key) ?? [] }))),
    others: [...others.entries()]
      .map(([combo, list]) => ({
        key: parseCombo(combo)?.key ?? combo,
        combo,
        rows: list,
      }))
      .sort((a, b) => a.combo.localeCompare(b.combo)),
  };
}

export function keyboardEntryLabel(rows: HotkeyRow[]): string {
  return [...new Set(rows.map(row => row.source === "external" && !row.candidates.length
    ? t("hotkeyKeyUnknown") : rowDisplayLabel(row)))].join(" / ");
}

export function keyboardEntryTitle(rows: HotkeyRow[]): string {
  return rows.map(row => {
    const conflict = row.conflict ? ` · ${t("hotkeyStatusConflict")}` : "";
    return `${appLabel(row)} · ${rowDisplayLabel(row)}${conflict}`;
  }).join(" / ");
}

export type EditTarget = {
  app_id: string;
  app_name: string;
  id: string;
  label: string;
  combos: string[];
  /** 能否设多组 */
  multiple: boolean;
  /** 正在改第几组；等于组数时是新加一组 */
  slot: number;
};

function rowKey(row: HotkeyRow): string {
  return row.app_id + "\u0000" + row.id;
}

export function combosForFunction(rows: HotkeyRow[], appId: string, key: string): string[] {
  const combos: string[] = [];
  for (const row of rows) {
    if (row.app_id === appId && row.id === key && row.combo && !combos.includes(row.combo)) {
      combos.push(row.combo);
    }
  }
  return combos;
}

export function editTarget(rows: HotkeyRow[], row: HotkeyRow): EditTarget {
  const combos = combosForFunction(rows, row.app_id, row.id);
  return {
    app_id: row.app_id,
    app_name: row.app_name || row.app_id,
    id: row.id,
    label: row.label || row.id,
    combos,
    multiple: row.multiple,
    slot: row.combo ? Math.max(0, combos.indexOf(row.combo)) : 0,
  };
}

/** 把组合放进第 slot 组：替换原来的，或在末尾新加。别的组已有同样组合时不重复。 */
export function putCombo(combos: string[], slot: number, combo: string): string[] {
  const at = Math.min(slot, combos.length);
  const others = combos.filter((item, index) => index !== at && item !== combo);
  const before = combos.slice(0, at).filter(item => item !== combo).length;
  return [...others.slice(0, before), combo, ...others.slice(before)];
}

/** 能设多组的新加一组，只能设一组的换掉原来的。 */
export function targetWithCombo(target: EditTarget, combo: string): EditTarget {
  const combos = putCombo(target.combos, target.multiple ? target.combos.length : 0, combo);
  return { ...target, combos, slot: combos.indexOf(combo) };
}

export function assignableFeatures(rows: HotkeyRow[]): EditTarget[] {
  const result: EditTarget[] = [];
  const seen = new Set<string>();
  for (const row of sortRows(rows)) {
    if (!row.editable || row.source !== "managed") continue;
    const key = rowKey(row);
    if (seen.has(key)) continue;
    seen.add(key);
    result.push(editTarget(rows, row));
  }
  return result;
}

export function canClearConflicts(conflicts: HotkeyRow[]): boolean {
  return conflicts.length > 0 && conflicts.every(row => row.source === "managed" && row.editable);
}

export function clearCombos(conflicts: HotkeyRow[]): string[] {
  return [...new Set(conflicts
    .map(row => row.combo)
    .filter((combo): combo is string => combo !== null))];
}

export function conflictText(row: HotkeyRow): string {
  const combo = row.combo ?? "";
  if (row.source === "external") {
    return t("hotkeyConflictExternal")
      .replace("{combo}", combo)
      .replace("{owner}", ownerText(row));
  }
  if (row.source === "system") {
    return t("hotkeyConflictSystem").replace("{combo}", combo);
  }
  return t("hotkeyConflictWith")
    .replace("{combo}", combo)
    .replace("{app}", appLabel(row))
    .replace("{label}", row.label || row.id);
}

export type CheckPayload = { id: string; key: string; combos: string[] };
export type AssignPayload = { id: string; key: string; combos: string[]; clear: string[] };

export function checkPayload(target: EditTarget, combos: string[]): CheckPayload {
  return { id: target.app_id, key: target.id, combos: [...combos] };
}

export function assignPayload(target: EditTarget, combos: string[], clear: string[]): AssignPayload {
  return { id: target.app_id, key: target.id, combos: [...combos], clear: [...clear] };
}
