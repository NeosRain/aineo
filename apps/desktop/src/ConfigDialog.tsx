import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { t } from "./i18n";
import { runState } from "./runState";
import type { Config, SetOutcome } from "./model/settings";

type Backup = { name: string; modified_ms: number; size: number };
export type ConfigTarget = { config: Config; mode: "editRaw" | "backups" };

function backupLabel(copy: Backup) {
  return new Date(copy.modified_ms).toLocaleString() + " · " + copy.size.toLocaleString() + " " + t("bytes");
}

export function ConfigDialog({ id, target, close, saved }: {
  id: string; target: ConfigTarget; close: () => void; saved: (result: SetOutcome) => void;
}) {
  const { config, mode } = target;
  const key = config.id;
  const [text, setText] = useState<string>();
  const [copies, setCopies] = useState<Backup[]>();
  const [selected, select] = useState<Backup>();
  const [error, setError] = useState("");
  const [saving, setSaving] = useState(false);

  useEffect(() => {
    let active = true;
    async function load() {
      try {
        if (mode === "editRaw") {
          const raw = config.exists || config.error ? await invoke<string>("read_config", { id, key }) : "";
          if (active) setText(raw);
        } else {
          const list = await invoke<Backup[]>("list_backups", { id, key });
          if (active) setCopies(list);
        }
      } catch (e) {
        if (active) setError(String(e));
      }
    }
    load();
    return () => { active = false; };
  }, [id, key, config, mode]);

  async function save() {
    setSaving(true);
    setError("");
    try {
      const outcome = selected
        ? await runState<SetOutcome>("restore_backup", id, { key, name: selected.name })
        : await runState<SetOutcome>("write_config", id, { key, text });
      saved(outcome);
    } catch (e) {
      setError(String(e));
      setSaving(false);
    }
  }

  function cancel() {
    if (selected) { select(undefined); setError(""); }
    else close();
  }

  return <dialog className="config-dialog" ref={el => { if (el && !el.open) el.showModal(); }}
    onCancel={e => { e.preventDefault(); if (!saving) cancel(); }}>
    <h2>{t(selected ? "confirmRestore" : mode)}</h2>
    <p className="setting-help">{config.path}</p>
    {text === undefined && !copies && !error && <p>{t("loading")}</p>}
    {text !== undefined && <textarea aria-label={config.path} spellCheck={false}
      value={text} disabled={saving} onChange={e => setText(e.target.value)}/>}
    {selected ? <>
      <p>{backupLabel(selected)} · {selected.name}</p>
      <p>{t("restoreHint")}</p>
    </> : copies && (copies.length ? <div className="backup-list">
      {copies.map(copy => <div className="setting-row" key={copy.name}>
        <span title={copy.name}>{backupLabel(copy)}</span>
        <button onClick={() => select(copy)}>{t("restore")}</button>
      </div>)}
    </div> : <p>{t("noBackups")}</p>)}
    {error && <p role="alert">{error}</p>}
    <footer>
      <button disabled={saving} onClick={cancel}>{t(mode === "backups" && !selected ? "close" : "cancel")}</button>
      {(selected || text !== undefined) && <button className="primary" disabled={saving} onClick={save}>
        {t(selected ? "restore" : "save")}
      </button>}
    </footer>
  </dialog>;
}
