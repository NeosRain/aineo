import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { t } from "./i18n";
import { apiOptions, type Summary } from "./model/api";

type Selection = { kinds: string[]; choice: string; connections: Summary[] };

export function AppApi({ id, busy, revision }: { id: string; busy: boolean; revision: number }) {
  const [data, setData] = useState<Selection | null>(null);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState("");
  useEffect(() => {
    let active = true;
    invoke<Selection | null>("app_connection", { id }).then(value => {
      if (active) { setData(value); setError(""); }
    }).catch(e => { if (active) setError(String(e)); });
    return () => { active = false; };
  }, [id, revision]);

  async function select(choice: string) {
    setSaving(true);
    try {
      await invoke("set_app_connection", { id, choice });
      setData(old => old && { ...old, choice });
      setError("");
    } catch (e) { setError(String(e)); }
    finally { setSaving(false); }
  }

  if (!data && !error) return null;
  const options = data ? apiOptions(data.connections, data.kinds) : [];
  return <>
    <dt>{t("connection")}</dt>
    <dd>
      {data && <select aria-label={t("connection")} disabled={busy || saving} value={data.choice}
        onChange={e => select(e.target.value)}>
        {!options.some(o => o.value === data.choice) &&
          <option disabled value={data.choice}>{data.choice} · {t("incompatible")}</option>}
        {options.map(o => <option value={o.value} key={o.value}>{o.label}</option>)}
      </select>}
      {error && <div role="alert">{error}</div>}
    </dd>
  </>;
}
