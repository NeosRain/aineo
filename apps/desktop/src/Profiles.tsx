import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { applyLabel, rowStyle, type Row } from "./model/profile";
import { t } from "./i18n";

type ProfileRef = { name: string; description: string; file: string };
type Preview = { name: string; app: string } & (
  { id: string; description: string; rows: Row[] } | { candidates: string[] }
);

function show(el: HTMLDialogElement | null) {
  if (el && !el.open) el.showModal();
}

function Comparison({ rows }: { rows: Row[] }) {
  return <table style={{ width: "100%", tableLayout: "fixed", textAlign: "left", borderSpacing: "0 6px" }}>
    <thead><tr>{(["profileItem", "currentValue", "wantedValue", "compareStatus"] as const).map(key =>
      <th key={key}>{t(key)}</th>)}</tr></thead>
    <tbody>{rows.map((row, i) => {
      const { text, ...style } = rowStyle(row.status, row.reason);
      return <tr key={i} style={{ ...style, background: row.status === "change" ? "var(--acc-soft)" : undefined }}>
        <td>{row.label}<div className="setting-help">{row.key}</div></td>
        <td>{row.current == null ? t("unset") : JSON.stringify(row.current)}</td>
        <td>{JSON.stringify(row.wanted)}</td>
        <td style={{ color: row.status === "skip" ? "var(--warn)" : undefined }}>{text}</td>
      </tr>;
    })}</tbody>
  </table>;
}

export function ProfileImport({ text, id, close, applied }: {
  text: string; id?: string; close: () => void; applied: (id: string, message: string) => void;
}) {
  const [target, setTarget] = useState(id);
  useEffect(() => setTarget(id), [id, text]);
  const [data, setData] = useState<Preview>();
  const [error, setError] = useState("");
  const [saving, setSaving] = useState(false);

  useEffect(() => {
    let active = true;
    setData(undefined);
    setError("");
    invoke<Preview>("profile_preview", { id: target, text }).then(result => {
      if (active) setData(result);
    }).catch(e => { if (active) setError(String(e)); });
    return () => { active = false; };
  }, [target, text]);

  async function apply(id: string) {
    setSaving(true);
    try {
      const result = await invoke<{ needs_restart: boolean }>("profile_apply", { id, text });
      applied(id, t("profileApplied") + (result.needs_restart ? " · " + t("profileRestart") : ""));
      close();
    } catch (e) {
      setError(String(e));
      setSaving(false);
    }
  }

  return <dialog className="config-dialog" ref={show} onCancel={e => saving ? e.preventDefault() : close()}>
    <h2>{t("applyProfile")}{data?.name && " · " + data.name}</h2>
    {!data && !error && <p>{t("loading")}</p>}
    {data && ("candidates" in data ? <>
      <p>{data.app} · {t(data.candidates.length ? "pickTarget" : "noTarget")}</p>
      <div className="setting-row">{data.candidates.map(id =>
        <button key={id} onClick={() => setTarget(id)}>{id}</button>)}</div>
    </> : <>
      <p>{data.app} → <strong>{data.id}</strong>　{data.description}</p>
      <Comparison rows={data.rows}/>
      <p className="setting-help">{t("profileConfirm")}</p>
    </>)}
    {error && <p role="alert">{error}</p>}
    <footer>
      <button disabled={saving} onClick={close}>{t("cancel")}</button>
      {data && "rows" in data && <button className="primary"
        disabled={saving || !data.rows.some(row => row.status === "change")} onClick={() => apply(data.id)}>
        {applyLabel(data.rows.map(row => row.status))}
      </button>}
    </footer>
  </dialog>;
}

function ProfileExport({ id, close }: { id: string; close: (saved?: boolean) => void }) {
  const [rows, setRows] = useState<Row[]>();
  const [pick, setPick] = useState<string[]>([]);
  const [name, setName] = useState(id);
  const [description, setDescription] = useState("");
  const [error, setError] = useState("");
  const [saving, setSaving] = useState(false);

  useEffect(() => {
    let active = true;
    invoke<string>("profile_export", { id, name: id, description: "" })
      .then(text => invoke<Preview>("profile_preview", { id, text }))
      .then(result => {
        if (active && "rows" in result) {
          setRows(result.rows);
          setPick(result.rows.map(row => row.key));
        }
      }).catch(e => { if (active) setError(String(e)); });
    return () => { active = false; };
  }, [id]);

  async function save() {
    setSaving(true);
    try {
      const text = await invoke<string>("profile_export", { id, name, description, pick });
      const link = document.createElement("a");
      link.href = URL.createObjectURL(new Blob([text], { type: "application/octet-stream" }));
      link.download = id + ".aineo-profile";
      link.click();
      setTimeout(() => URL.revokeObjectURL(link.href), 1000);
      close(true);
    } catch (e) {
      setError(String(e));
      setSaving(false);
    }
  }

  return <dialog ref={show} onCancel={e => saving ? e.preventDefault() : close()}>
    <h2>{t("exportProfile")}</h2>
    <fieldset disabled={saving}>
      <label>{t("profileName")}<input value={name} onChange={e => setName(e.target.value)}/></label>
      <label>{t("description")}<input value={description} onChange={e => setDescription(e.target.value)}/></label>
      {rows?.map(row => <label key={row.key}>
        <input type="checkbox" checked={pick.includes(row.key)} onChange={e =>
          setPick(e.target.checked ? [...pick, row.key] : pick.filter(key => key !== row.key))}/>
        {" "}{row.label} · {row.key} = {JSON.stringify(row.current)}
      </label>)}
    </fieldset>
    {error && <p role="alert">{error}</p>}
    {!error && !rows?.length && <p>{t(rows ? "noValues" : "loading")}</p>}
    <footer>
      <button disabled={saving} onClick={() => close()}>{t("cancel")}</button>
      <button className="primary" disabled={!pick.length || !name.trim() || saving} onClick={save}>{t("save")}</button>
    </footer>
  </dialog>;
}

export function Profiles({ id, busy, revision, changed, notify }: {
  id: string; busy: boolean; revision: number; changed: () => void; notify: (message: string) => void;
}) {
  const file = useRef<HTMLInputElement>(null);
  const [exporting, setExporting] = useState(false);
  const [text, setText] = useState<string>();
  const [last, setLast] = useState<string | null>(null);
  const [list, setList] = useState<ProfileRef[]>();
  const [working, setWorking] = useState(false);
  const disabled = busy || working;

  useEffect(() => {
    let active = true;
    invoke<string | null>("profile_last", { id }).then(name => {
      if (active) setLast(name);
    }).catch(e => { if (active) notify(String(e)); });
    return () => { active = false; };
  }, [id, revision, notify]);

  async function run(operation: () => Promise<void>) {
    setWorking(true);
    try { await operation(); }
    catch (e) { notify(String(e)); }
    finally { setWorking(false); }
  }

  return <section>
    <h3>{t("profiles")}</h3>
    <div className="panel">
      <div className="setting-row">
        <button disabled={disabled} onClick={() => setExporting(true)}>{t("exportProfile")}</button>
        <input hidden type="file" ref={file} accept=".aineo-profile,.toml" onChange={e => {
          const selected = e.target.files?.[0];
          e.target.value = "";
          if (selected) void run(async () => setText(await selected.text()));
        }}/>
        <button disabled={disabled} onClick={() => file.current?.click()}>{t("applyProfile")}</button>
        <button disabled={disabled} aria-expanded={!!list} onClick={() => run(async () =>
          setList(list ? undefined : await invoke<ProfileRef[]>("profile_list", { id })))}>
          {working ? t("loading") : t("recommended")}
        </button>
        <div className="setting-help" style={{ width: "100%" }}>{t("profileHint")}</div>
      </div>
      {last !== null && <div className="setting-row">
        <span className="setting-label">{t("profileApplied")} · {last}</span>
        <button disabled={disabled} onClick={() => run(async () => {
          await invoke("profile_undo", { id });
          changed();
          notify(t("profileUndone"));
        })}>{t("undoProfile")}</button>
      </div>}
      {list && !list.length && <div className="setting-row">{t("noProfiles")}</div>}
      {list?.map(item => <div className="setting-row" key={item.file}>
        <div className="setting-label">{item.name}<div className="setting-help">{item.description}</div></div>
        <button disabled={disabled} onClick={() => run(async () =>
          setText(await invoke<string>("profile_download", { id, file: item.file })))}>{t("applyProfile")}</button>
      </div>)}
    </div>
    {exporting && <ProfileExport id={id} close={saved => {
      setExporting(false);
      if (saved) notify(t("profileSaved"));
    }}/>}
    {text !== undefined && <ProfileImport text={text} id={id} close={() => setText(undefined)}
      applied={(_, message) => { changed(); notify(message); }}/>}
  </section>;
}
