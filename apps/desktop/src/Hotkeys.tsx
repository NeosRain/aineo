import { useEffect, useRef, useState, type CSSProperties, type KeyboardEvent } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Search16Regular } from "@fluentui/react-icons";
import { t } from "./i18n";
import { iconColor, type AppView } from "./model/apps";
import { restartPending } from "./model/search";
import {
  HOTKEY_FILTERS, KEY_OPTIONS, assignPayload, assignableFeatures, canClearConflicts,
  checkPayload, clearCombos, comboFor, comboFromKeyEvent, comboParts, conflictText,
  editTarget, filterCounts, filterLabel, filterRows, formatCombo, keyboardEntryLabel,
  keyboardEntryTitle, keyboardGroups, keyboardModel, keyLabel, ownerHint, ownerText,
  parseCombo, putCombo, searchRows, sortRows, statusText, appLabel, targetWithCombo,
  type EditTarget, type HotkeyFilter, type HotkeyOverview, type HotkeyRow, type HotkeyView,
  type ModifierState, type ParsedCombo,
} from "./model/hotkeys";

export function ComboKeys({ combo }: { combo: string }) {
  const parts = comboParts(combo);
  return <span className="hotkey-combo">
    {parts.map((part, index) => <span className="hotkey-combo-part" key={`${part}-${index}`}>
      {index > 0 && <span className="hotkey-plus" aria-hidden>+</span>}
      <kbd>{part}</kbd>
    </span>)}
  </span>;
}

export function HotkeyRowView({ row, onEdit }: {
  row: HotkeyRow;
  onEdit?: (row: HotkeyRow) => void;
}) {
  const status = statusText(row);
  const classes = [
    "hotkey-row",
    row.conflict ? "hotkey-row-conflict" : "",
    row.combo === null ? "hotkey-row-unset" : "",
    !row.enabled ? "hotkey-row-disabled" : "",
  ].filter(Boolean).join(" ");
  const content = <>
    <span className="hotkey-col-key" role="cell">
      {row.combo ? <ComboKeys combo={row.combo}/> : <span className="hotkey-unset">{t("hotkeyUnset")}</span>}
    </span>
    <span className="hotkey-col-app" role="cell">
      {row.source === "external"
        ? <span className="hotkey-owner">{ownerText(row)}</span>
        : <>
          <span className="hotkey-app-icon" aria-hidden
            style={{ backgroundColor: iconColor(row.app_id || row.app_name) }}>
            {Array.from(appLabel(row))[0]}
          </span>
          <span>{appLabel(row)}</span>
        </>}
    </span>
    <span className="hotkey-col-feature" role="cell">
      {row.source === "external"
        ? <span className="hotkey-owner">{ownerHint(row)}</span> : (row.label || row.id)}
      {row.error && <span className="hotkey-row-error" role="alert">{row.error}</span>}
    </span>
    <span className="hotkey-col-status" role="cell">
      {status && <span className={row.conflict ? "hotkey-status hotkey-status-conflict" : "hotkey-status"}>
        {status}
      </span>}
    </span>
  </>;
  if (row.editable && onEdit) {
    const name = t("hotkeyEditRow")
      .replace("{app}", appLabel(row))
      .replace("{label}", row.label || row.id);
    return <button type="button" className={classes} role="row" aria-label={name}
      onClick={() => onEdit(row)}>
      {content}
    </button>;
  }
  return <div className={classes} role="row">{content}</div>;
}

export function HotkeyList({ rows, filter, query, onFilterChange, onEdit }: {
  rows: HotkeyRow[];
  filter: HotkeyFilter;
  query: string;
  onFilterChange: (filter: HotkeyFilter) => void;
  onEdit: (row: HotkeyRow) => void;
}) {
  const searched = searchRows(sortRows(rows), query);
  const counts = filterCounts(searched);
  const visible = filterRows(searched, filter);
  return <div className="hotkeys-list-view">
    <div className="tabs hotkey-filters" role="group" aria-label={t("hotkeys")}>
      {HOTKEY_FILTERS.map(item => <button key={item} type="button" className="hotkey-filter"
        aria-pressed={filter === item} onClick={() => onFilterChange(item)}>
        <span>{filterLabel(item)}</span>
        <span className="hotkey-filter-count">{counts[item]}</span>
      </button>)}
    </div>
    {visible.length === 0
      ? <p className="hotkey-empty">{t("hotkeyNone")}</p>
      : <div className="hotkey-table" role="table" aria-label={t("hotkeys")}>
        <div className="hotkey-row hotkey-table-head" role="row">
          <span className="hotkey-col-key" role="columnheader">{t("hotkeyColumnKey")}</span>
          <span className="hotkey-col-app" role="columnheader">{t("hotkeyColumnApp")}</span>
          <span className="hotkey-col-feature" role="columnheader">{t("hotkeyColumnFeature")}</span>
          <span className="hotkey-col-status" role="columnheader">{t("hotkeyColumnStatus")}</span>
        </div>
        {visible.map((row, index) => <HotkeyRowView key={`${row.app_id}:${row.id}:${row.combo ?? "unset"}:${index}`}
          row={row} onEdit={onEdit}/>)}
      </div>}
    {filter !== "unset" && counts.unset > 0 && <div className="hotkey-footer">
      <button type="button" className="hotkey-more-unset" onClick={() => onFilterChange("unset")}>
        {t("hotkeyMoreUnset").replace("{n}", String(counts.unset))}
      </button>
    </div>}
  </div>;
}

function keyButtonClass(entries: HotkeyRow[], external: boolean, conflict: boolean) {
  return [
    "hotkey-key",
    entries.length ? "hotkey-key-occupied" : "hotkey-key-empty",
    conflict ? "hotkey-key-conflict" : "",
    external ? "hotkey-key-external" : "",
    entries.some(entry => !entry.enabled) ? "hotkey-key-disabled" : "",
  ].filter(Boolean).join(" ");
}

export function HotkeyKeyboard({ rows, query, onEdit, initialSelectedKey }: {
  rows: HotkeyRow[];
  query: string;
  onEdit: (target: EditTarget) => void;
  initialSelectedKey?: string;
}) {
  const [modifiers, setModifiers] = useState<string>();
  const [selectedKey, setSelectedKey] = useState<string | undefined>(initialSelectedKey);
  const sorted = sortRows(rows);
  const matched = new Set(searchRows(sorted, query));
  const groups = keyboardGroups(sorted, [...matched]);
  const active = groups.find(group => group.modifiers === modifiers)
    ?? groups.find(group => group.count > 0) ?? groups[0];
  // 搜索只压暗对不上的键，不能让被占用的键看起来空着。
  const model = keyboardModel(sorted, active.modifiers);
  const dimmed = (entries: HotkeyRow[]) =>
    query.trim() !== "" && !entries.some(entry => matched.has(entry));
  const selectedRows = selectedKey ? rows.filter(row => row.combo === selectedKey) : [];
  const features = assignableFeatures(rows);
  const legendApps = [...new Map<string, string>(sorted
    .filter(row => row.app_id && row.combo)
    .map(row => [row.app_id, row.app_name || row.app_id] as [string, string])).entries()];

  return <div className="hotkeys-keyboard-view">
        <div className="tabs hotkey-keyboard-groups" role="group" aria-label={t("hotkeyModifiers")}>
          {groups.map(group => <button key={group.modifiers || "none"} type="button"
            aria-pressed={group === active}
            onClick={() => { setModifiers(group.modifiers); setSelectedKey(undefined); }}>
            <span className="hotkey-group-label">{group.label}</span>
            <span className="hotkey-filter-count">{group.count}</span>
          </button>)}
        </div>
        <div className="hotkey-keyboard panel" role="group" aria-label={t("hotkeyViewKeyboard")}>
          {model.rows.map((row, rowIndex) => <div className="hotkey-key-row" key={rowIndex}>
            {row.map((def, keyIndex) => {
              const entries = def.entries;
              const occupied = entries.length > 0;
              const conflict = entries.some(entry => entry.conflict);
              const external = entries.some(entry => entry.source === "external");
              const combo = comboFor(active.modifiers, def.key);
              const primary = entries.find(entry => entry.source === "managed" && entry.app_id)
                ?? entries.find(entry => entry.app_id)
                ?? entries[0];
              const style: CSSProperties = { flex: def.width ?? 1 };
              if (primary && primary.app_id) style.backgroundColor = iconColor(primary.app_id);
              const title = occupied ? keyboardEntryTitle(entries) : def.label;
              if (["Ctrl", "Alt", "Shift", "Win"].includes(def.key)) {
                return <div key={`${rowIndex}-${keyIndex}-${def.key}`}
                  className="hotkey-key hotkey-key-modifier" style={style}>
                  <span className="hotkey-key-name">{def.label}</span>
                </div>;
              }
              return <button type="button" key={`${rowIndex}-${keyIndex}-${def.key}`}
                className={keyButtonClass(entries, external, conflict)
                  + (primary?.app_id ? " hotkey-key-app" : "")
                  + (dimmed(entries) ? " hotkey-key-dim" : "")} style={style}
                data-key={def.key} aria-pressed={selectedKey === combo}
                aria-label={`${def.label}：${occupied ? title : t("hotkeyLegendEmpty")}`}
                title={title} onClick={() => setSelectedKey(combo)}>
                <span className="hotkey-key-name">{def.label}</span>
                {occupied && <b className="hotkey-key-function">{keyboardEntryLabel(entries)}</b>}
                {conflict && <span className="hotkey-key-flag">{t("hotkeyStatusConflict")}</span>}
              </button>;
            })}
          </div>)}
        </div>
        <div className="hotkey-legend">
          {legendApps.map(([id, name]) => <span key={id}>
            <i className="hotkey-swatch" style={{ backgroundColor: iconColor(id) }}/>{name}
          </span>)}
          <span><i className="hotkey-swatch hotkey-swatch-empty"/>{t("hotkeyLegendEmpty")}</span>
          <span><i className="hotkey-swatch hotkey-swatch-external"/>{t("hotkeyLegendExternal")}</span>
          <span><i className="hotkey-swatch hotkey-swatch-conflict"/>{t("hotkeyLegendConflict")}</span>
        </div>
        {model.others.length > 0 && <div className="hotkey-others">
          <h3>{t("hotkeyKeyOther")}</h3>
          <div className="hotkey-other-list">
            {model.others.map(other => {
              const conflict = other.rows.some(row => row.conflict);
              const external = other.rows.some(row => row.source === "external");
              const classes = [
                "hotkey-other-key",
                conflict ? "hotkey-row-conflict" : "",
                external ? "hotkey-other-external" : "",
                dimmed(other.rows) ? "hotkey-key-dim" : "",
              ].filter(Boolean).join(" ");
              return <button key={other.combo} type="button" className={classes}
                aria-pressed={selectedKey === other.combo}
                title={keyboardEntryTitle(other.rows)} onClick={() => setSelectedKey(other.combo)}>
                <ComboKeys combo={other.combo}/>
                <span>{keyboardEntryLabel(other.rows)}</span>
                {conflict && <span className="hotkey-status hotkey-status-conflict">{t("hotkeyStatusConflict")}</span>}
              </button>;
            })}
          </div>
        </div>}
    {selectedKey && <div className="panel hotkey-key-detail">
      {selectedRows.length > 0
        ? <>
          <h3>{t("hotkeyOwnersTitle").replace("{combo}", selectedKey)}</h3>
          {selectedRows.map((row, index) => <HotkeyRowView key={`${row.app_id}:${row.id}:${index}`}
            row={row} onEdit={row => onEdit(editTarget(rows, row))}/>)}
        </>
        : <>
          <h3>{t("hotkeyEmptyKeyTitle").replace("{combo}", selectedKey)}</h3>
          {features.length > 0
            ? <div className="hotkey-feature-list">
              {features.map(feature => <button key={`${feature.app_id}:${feature.id}`} type="button"
                onClick={() => onEdit(targetWithCombo(feature, selectedKey))}>
                <span>{feature.app_name} · {feature.label}</span>
                {feature.combos.length > 0 && <span className="hotkey-owner">
                  {t("hotkeyFeatureNow").replace("{combos}", feature.combos.join(t("hotkeyOwnerSep")))}
                </span>}
              </button>)}
            </div>
            : <p className="setting-help">{t("hotkeyNoEditable")}</p>}
        </>}
    </div>}
    {!selectedKey && <p className="setting-help">{t("hotkeySelectKeyHint")}</p>}
  </div>;
}

export function checkHotkeys(target: EditTarget, combos: string[]) {
  return invoke<HotkeyRow[]>("hotkeys_check", checkPayload(target, combos));
}

export function commitHotkeys(target: EditTarget, combos: string[], clear: string[]) {
  return invoke<string[]>("hotkeys_assign", assignPayload(target, combos, clear));
}

export async function confirmHotkeys(
  target: EditTarget, combos: string[],
): Promise<{ conflicts: HotkeyRow[] } | { restart: string[] }> {
  const conflicts = await checkHotkeys(target, combos);
  if (conflicts.length) return { conflicts };
  return { restart: await commitHotkeys(target, combos, []) };
}

const MODIFIER_KEYS: readonly (keyof ModifierState)[] = ["ctrl", "alt", "shift", "win"];
const MODIFIER_LABELS: Record<keyof ModifierState, string> = {
  ctrl: "Ctrl", alt: "Alt", shift: "Shift", win: "Win",
};

function manualFrom(combo: string | undefined): ParsedCombo {
  return (combo && parseCombo(combo))
    || { ctrl: false, alt: false, shift: false, win: false, key: "" };
}

export function HotkeyEditor({ target, onSaved, onClose, initialConflicts }: {
  target: EditTarget;
  onSaved: (restart: string[]) => void;
  onClose: () => void;
  initialConflicts?: HotkeyRow[];
}) {
  const [combos, setCombos] = useState<string[]>(target.combos);
  const [slot, setSlot] = useState(target.slot);
  const recorder = useRef<HTMLInputElement>(null);
  const [manual, setManual] = useState(() => manualFrom(target.combos[target.slot]));
  const [conflicts, setConflicts] = useState<HotkeyRow[]>(initialConflicts ?? []);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState("");

  function changeCombos(next: string[], nextSlot: number) {
    setCombos(next);
    setSlot(nextSlot);
    setConflicts([]);
    setError("");
  }

  function selectSlot(index: number) {
    setSlot(index);
    setManual(manualFrom(combos[index]));
    recorder.current?.focus();
  }

  function writeCombo(combo: string) {
    const next = putCombo(combos, slot, combo);
    changeCombos(next, next.indexOf(combo));
    setManual(manualFrom(combo));
  }

  function removeCombos(next: string[]) {
    changeCombos(next, 0);
    setManual(manualFrom(next[0]));
  }

  function record(event: KeyboardEvent<HTMLInputElement>) {
    // Tab 和 Esc 单独按时留给焦点切换和关闭对话框。
    const held = event.ctrlKey || event.altKey || event.metaKey;
    if (!held && (event.key === "Tab" || (event.key === "Escape" && !event.shiftKey))) return;
    const combo = comboFromKeyEvent({
      key: event.key, code: event.code,
      ctrlKey: event.ctrlKey, altKey: event.altKey, shiftKey: event.shiftKey, metaKey: event.metaKey,
    });
    if (!combo) return;
    event.preventDefault();
    writeCombo(combo);
  }

  function changeManual(change: Partial<ParsedCombo>) {
    const next = { ...manual, ...change };
    const combo = next.key ? formatCombo(next, next.key) : null;
    if (combo) writeCombo(combo);
    else setManual(next);
  }

  async function save() {
    setSaving(true);
    setError("");
    try {
      const result = await confirmHotkeys(target, combos);
      if ("conflicts" in result) {
        setConflicts(result.conflicts);
        setSaving(false);
        return;
      }
      onSaved(result.restart);
    } catch (e) {
      setError(String(e));
      setSaving(false);
    }
  }

  async function saveWithClear(clear: string[]) {
    setSaving(true);
    setError("");
    try {
      onSaved(await commitHotkeys(target, combos, clear));
    } catch (e) {
      setError(String(e));
      setSaving(false);
    }
  }

  function showDialog(el: HTMLDialogElement | null) {
    if (el && !el.open) el.showModal();
  }

  return <dialog className="hotkey-dialog" ref={showDialog}
    onCancel={e => { e.preventDefault(); if (!saving) onClose(); }}>
    <h2>{t("hotkeyEditTitle")}</h2>
    <p className="setting-help">{target.app_name} · {target.label}</p>
    <label className="hotkey-record-label">
      {t("hotkeyPressKey")}
      <input className="hotkey-record" ref={recorder} readOnly aria-label={t("hotkeyPressKey")}
        value={combos[slot] ?? ""} autoFocus
        placeholder={t("hotkeyPressPlaceholder")} disabled={saving} onKeyDown={record}/>
    </label>
    <p className="setting-help">{t("hotkeyPressHint")}</p>
    <div className="hotkey-manual">
      {MODIFIER_KEYS.map(key => <label key={key}>
        <input type="checkbox" checked={manual[key]} disabled={saving}
          onChange={e => changeManual({ [key]: e.target.checked })}/>{MODIFIER_LABELS[key]}
      </label>)}
      <select aria-label={t("hotkeyKeySelect")} value={manual.key} disabled={saving}
        onChange={e => changeManual({ key: e.target.value })}>
        <option value="">{t("hotkeyChooseKey")}</option>
        {KEY_OPTIONS.map(key => <option key={key} value={key}>{keyLabel(key)}</option>)}
      </select>
      {!target.multiple && combos.length > 0 && <button type="button" disabled={saving}
        onClick={() => removeCombos([])}>{t("hotkeyClearCombos")}</button>}
    </div>
    {target.multiple && <div className="hotkey-editor-combos">
      {combos.length === 0 && <p className="setting-help">{t("hotkeyNoCombos")}</p>}
      {combos.map((combo, index) => <div className="hotkey-editor-combo" key={combo}>
        <button type="button" aria-pressed={index === slot} disabled={saving}
          aria-label={t("hotkeyChangeCombo").replace("{combo}", combo)}
          onClick={() => selectSlot(index)}><ComboKeys combo={combo}/></button>
        <button type="button" disabled={saving}
          aria-label={t("hotkeyRemoveCombo").replace("{combo}", combo)}
          onClick={() => removeCombos(combos.filter(item => item !== combo))}>
          {t("hotkeyRemove")}
        </button>
      </div>)}
      {combos.length > 0 && <button type="button" aria-pressed={slot === combos.length}
        disabled={saving} onClick={() => selectSlot(combos.length)}>{t("hotkeyAddCombo")}</button>}
    </div>}
    {conflicts.length > 0 && <div className="hotkey-conflicts" role="alert">
      {conflicts.map((row, index) => <p key={`${row.app_id}:${row.id}:${index}`}>{conflictText(row)}</p>)}
      <div className="hotkey-conflict-actions">
        <button type="button" disabled={saving} onClick={() => setConflicts([])}>
          {t("hotkeyChooseAnother")}
        </button>
        {canClearConflicts(conflicts) && <button type="button" disabled={saving}
          onClick={() => void saveWithClear(clearCombos(conflicts))}>
          {t("hotkeyClearOther")}
        </button>}
        <button type="button" disabled={saving} onClick={() => void saveWithClear([])}>
          {t("hotkeyForceSave")}
        </button>
      </div>
    </div>}
    {error && <p role="alert">{error}</p>}
    <footer>
      <button type="button" disabled={saving} onClick={onClose}>{t("cancel")}</button>
      {conflicts.length === 0 && <button type="button" className="primary" disabled={saving}
        onClick={() => void save()}>
        {saving ? t("hotkeySaving") : t("save")}
      </button>}
    </footer>
  </dialog>;
}

const VIEW_KEY = "aineo.hotkeys.view";

function readView(): HotkeyView {
  try {
    if (typeof localStorage !== "undefined" && localStorage.getItem(VIEW_KEY) === "keyboard") {
      return "keyboard";
    }
  } catch (e) {
    console.warn(t("hotkeyViewReadFailed"), e);
  }
  return "list";
}

function rememberView(view: HotkeyView) {
  try {
    if (typeof localStorage !== "undefined") localStorage.setItem(VIEW_KEY, view);
  } catch (e) {
    console.warn(t("hotkeyViewSaveFailed"), e);
  }
}

export function Hotkeys({ apps, restart, notify }: {
  apps: AppView[];
  restart: (app: AppView) => Promise<boolean>;
  notify: (message: string) => void;
}) {
  const [overview, setOverview] = useState<HotkeyOverview>();
  const [error, setError] = useState("");
  const [view, setView] = useState<HotkeyView>(readView);
  const [filter, setFilter] = useState<HotkeyFilter>("all");
  const [query, setQuery] = useState("");
  const [target, setTarget] = useState<EditTarget>();
  const [pending, setPending] = useState<Set<string>>(new Set());
  const [restarting, setRestarting] = useState<Set<string>>(new Set());
  const [revision, setRevision] = useState(0);
  const editing = useRef(false);
  editing.current = target !== undefined;

  useEffect(() => {
    if (typeof document === "undefined" || typeof window === "undefined") return;
    let active = true;
    let timer: number | undefined;
    async function read() {
      if (typeof document !== "undefined" && document.hidden) {
        if (active) timer = window.setTimeout(read, 3000);
        return;
      }
      if (editing.current) {
        if (active) timer = window.setTimeout(read, 3000);
        return;
      }
      try {
        const result = await invoke<HotkeyOverview>("hotkeys_overview");
        if (active) { setOverview(result); setError(""); }
      } catch (e) {
        if (active) setError(t("hotkeyLoadFailed") + " · " + String(e));
      } finally {
        if (active) timer = window.setTimeout(read, 3000);
      }
    }
    void read();
    return () => {
      active = false;
      if (timer !== undefined) window.clearTimeout(timer);
    };
  }, [revision]);

  function changeView(next: HotkeyView) {
    setView(next);
    rememberView(next);
  }

  async function restartApp(app: AppView) {
    setRestarting(old => new Set(old).add(app.id));
    try {
      const success = await restart(app);
      setPending(old => restartPending(old, app.id, success ? "restarted" : "failed"));
    } catch (e) {
      notify(String(e));
    } finally {
      setRestarting(old => {
        const next = new Set(old);
        next.delete(app.id);
        return next;
      });
    }
  }

  const rows = overview?.rows ?? [];
  return <div className="hotkeys-page">
    <header className="hotkey-page-header">
      <h1>{t("hotkeys")}</h1>
      <div className="tabs hotkey-view-switch" role="group" aria-label={t("hotkeys")}>
        {(["list", "keyboard"] as const).map(mode => <button key={mode} type="button"
          aria-pressed={view === mode} onClick={() => changeView(mode)}>
          {t(mode === "list" ? "hotkeyViewList" : "hotkeyViewKeyboard")}
        </button>)}
      </div>
      <div className="search hotkey-search">
        <Search16Regular/>
        <input type="search" placeholder={t("hotkeySearchPlaceholder")}
          aria-label={t("hotkeySearchPlaceholder")} value={query}
          onChange={e => setQuery(e.target.value)}/>
      </div>
    </header>
    {pending.size > 0 && <div className="hotkey-restarts">
      {[...pending].map(id => {
        const app = apps.find(item => item.id === id);
        return <div className="hotkey-restart" role="status" key={id}>
          <span>{(app?.name ?? id) + " · " + t("restartNeeded")}</span>
          {app?.running && <button type="button" disabled={restarting.has(id)}
            onClick={() => void restartApp(app)}>{t("restart")}</button>}
        </div>;
      })}
    </div>}
    {error && <p role="alert">{error}</p>}
    {overview?.errors.map(({ folder, reason }) => <p role="alert" key={folder}>{folder} · {reason}</p>)}
    {!overview && !error && <p>{t("loading")}</p>}
    {overview && (view === "list"
      ? <HotkeyList rows={rows} filter={filter} query={query}
        onFilterChange={setFilter} onEdit={row => setTarget(editTarget(rows, row))}/>
      : <HotkeyKeyboard rows={rows} query={query} onEdit={setTarget}/>)}
    {target && <HotkeyEditor
      key={`${target.app_id}:${target.id}:${target.combos.join("|")}`}
      target={target} onClose={() => setTarget(undefined)}
      onSaved={restartIds => {
        setTarget(undefined);
        setPending(old => {
          let next = old;
          for (const id of restartIds) next = restartPending(next, id, "required");
          return next;
        });
        setRevision(value => value + 1);
        notify(t("hotkeySaved"));
      }}/>}
  </div>;
}
