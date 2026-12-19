import { useState, type FormEvent } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Spinner } from "@fluentui/react-components";
import { t } from "./i18n";

export function AddDialog({ close }: { close: (added: boolean) => void }) {
  const [github, setGithub] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const data = new FormData(event.currentTarget);
    const field = (key: string) => String(data.get(key) ?? "").trim() || null;
    const target = field("target");
    if (!target) return setError(t("required"));
    setBusy(true);
    setError("");
    try {
      const options = { id: field("id"), entry: field("entry") };
      if (github) {
        await invoke("install", { ...options, repo: target, asset: field("asset"), noVerify: data.has("skip") });
      } else {
        await invoke("register", { ...options, path: target, copy: data.has("copy") });
      }
      close(true);
    } catch (e) {
      setError(t("failure") + " · " + String(e));
      setBusy(false);
    }
  }

  return <dialog ref={el => { if (el && !el.open) el.showModal(); }}
    onCancel={e => { e.preventDefault(); if (!busy) close(false); }} aria-label={t("add")}>
    <h2>{t("add")}</h2>
    <div className="tabs">
      {[false, true].map(remote => <button key={String(remote)} disabled={busy}
        aria-pressed={github === remote} onClick={() => { setGithub(remote); setError(""); }}>
        {t(remote ? "github-release" : "localTab")}
      </button>)}
    </div>
    <form onSubmit={submit}>
      <fieldset disabled={busy} key={String(github)}>
        <label>{t(github ? "repo" : "path")}<input name="target" required autoFocus
          placeholder={github ? t("repoHint") : undefined}/></label>
        <label>{t("id")}<input name="id"/></label>
        {github && <label>{t("asset")}<input name="asset" placeholder={t("auto")}/></label>}
        <label>{t("entry")}<input name="entry" placeholder={t("auto")}/></label>
        <label><input type="checkbox" name={github ? "skip" : "copy"}/>{t(github ? "skip" : "copyHint")}</label>
      </fieldset>
      {error && <p role="alert">{error}</p>}
      <footer>
        <button type="button" disabled={busy} onClick={() => close(false)}>{t("cancel")}</button>
        <button className="primary" disabled={busy}>{busy && <Spinner size="tiny"/>}{t("add")}</button>
      </footer>
    </form>
  </dialog>;
}
