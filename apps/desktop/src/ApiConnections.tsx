import { useEffect, useState, type FormEvent } from "react";
import { invoke } from "@tauri-apps/api/core";
import { t } from "./i18n";
import type { Connection } from "./model/api";

type Dialog = { mode: "add" } | { mode: "edit" | "remove"; conn: Connection };

export function ApiConnections() {
  const [items, setItems] = useState<Connection[]>([]);
  const [dialog, setDialog] = useState<Dialog>();
  const [busy, setBusy] = useState(false);
  const [result, setResult] = useState<{ id: string; text: string }>();
  const [error, setError] = useState("");
  const current = dialog && "conn" in dialog ? dialog.conn : undefined;

  useEffect(() => {
    let active = true;
    invoke<Connection[]>("list_connections").then(value => {
      if (active) setItems(value);
    }).catch(e => { if (active) setError(String(e)); });
    return () => { active = false; };
  }, []);

  async function change(operation: () => Promise<void>) {
    setBusy(true);
    setError("");
    setResult(undefined);
    try {
      await operation();
      setDialog(undefined);
      setItems(await invoke<Connection[]>("list_connections"));
    } catch (e) { setError(String(e)); }
    finally { setBusy(false); }
  }

  function save(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const form = new FormData(event.currentTarget);
    const field = (name: string) => String(form.get(name) ?? "").trim();
    const id = field("id");
    const conn = { id, name: field("name"), kind: field("kind"),
      base_url: field("url"), model: field("model") || null };
    const key = form.get("key");
    void change(async () => {
      await invoke(current ? "update_connection" : "add_connection", { conn });
      if (key) {
        try { await invoke("set_connection_key", { id, key }); }
        catch (e) { setError(t("apiSaved") + String(e)); }
      }
    });
  }

  async function test(id: string) {
    setBusy(true);
    setError("");
    setResult({ id, text: t("apiTesting") });
    try { setResult({ id, text: await invoke<string>("test_connection", { id }) }); }
    catch (e) { setError(String(e)); setResult(undefined); }
    finally { setBusy(false); }
  }

  function open(next?: Dialog) {
    setError("");
    setDialog(next);
  }

  return <section>
    <h3>{t("connection")}</h3>
    <p className="setting-help">{t("apiHint")}</p>
    {items.map(c => <div className="setting-row" key={c.id}>
      <div className="setting-label">
        <strong>{c.name}</strong> · {c.id} {c.is_default && <b> · {t("apiDefault")}</b>}
        <div className="setting-help">{c.kind} · {c.base_url}{c.model && " · " + c.model}</div>
        <span>{t(c.has_key ? "apiHas" : "apiMissing")}</span>
        {result?.id === c.id && <span role="status"> · {result.text}</span>}
      </div>
      {!c.is_default && <button disabled={busy}
        onClick={() => change(() => invoke("set_default_connection", { id: c.id }))}>{t("makeDefault")}</button>}
      <button disabled={busy} onClick={() => test(c.id)}>{t("apiTest")}</button>
      <button disabled={busy} onClick={() => open({ mode: "edit", conn: c })}>{t("editApi")}</button>
      <button disabled={busy} onClick={() => open({ mode: "remove", conn: c })}>{t("deleteApi")}</button>
    </div>)}
    <div className="metadata">
      <button className="primary" disabled={busy} onClick={() => open({ mode: "add" })}>{t("addApi")}</button>
    </div>
    {!dialog && error && <div role="alert">{error}</div>}
    {dialog && <dialog ref={el => { if (el && !el.open) el.showModal(); }}
      onCancel={e => { e.preventDefault(); if (!busy) open(); }}>
      {dialog.mode === "remove" ? <>
        <h2>{t("deleteApi")}「{dialog.conn.name}」？</h2>
        <p>{t("apiRemove")}</p>
        <footer>
          <button disabled={busy} onClick={() => open()}>{t("cancel")}</button>
          <button disabled={busy} className="danger"
            onClick={() => change(() => invoke("remove_connection", { id: dialog.conn.id }))}>{t("deleteApi")}</button>
        </footer>
      </> : <form autoComplete="off" onSubmit={save}>
        <h2>{current ? t("editApi") + t("connection") : t("addApi")}</h2>
        <fieldset disabled={busy}>
          <label>{t("apiId")}<input name="id" required readOnly={!!current} defaultValue={current?.id}
            pattern="[a-z0-9\-]{1,64}" placeholder="relay"/></label>
          <label>{t("apiName")}<input name="name" required defaultValue={current?.name}/></label>
          <label>{t("apiKind")} <select name="kind" defaultValue={current?.kind ?? "openai"}>
            <option>openai</option><option>anthropic</option><option>other</option>
          </select></label>
          <label>{t("apiUrl")}<input type="url" required name="url" defaultValue={current?.base_url}
            placeholder="https://example.com/v1"/></label>
          <label>{t("apiModel")}<input name="model" defaultValue={current?.model ?? ""}/></label>
          <label>{t("apiKey")}<input name="key" type="password" autoComplete="new-password"
            placeholder={current ? t("apiKeep") : undefined}/></label>
        </fieldset>
        <footer>
          <button disabled={busy} type="button" onClick={() => open()}>{t("cancel")}</button>
          <button disabled={busy} className="primary">{t("save")}</button>
        </footer>
      </form>}
      {error && <div role="alert">{error}</div>}
    </dialog>}
  </section>;
}
