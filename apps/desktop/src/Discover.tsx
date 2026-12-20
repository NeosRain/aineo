import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Spinner } from "@fluentui/react-components";
import { ArrowClockwise16Regular, CompassNorthwest20Regular, Search16Regular } from "@fluentui/react-icons";
import { Icon } from "./Detail";
import { filterCatalog, statusLabel, type CatalogApp, type Listing } from "./model/catalog";
import { decide, type Link } from "./model/link";
import { t } from "./i18n";

type Props = {
  open: (id: string, message: string) => void;
  link?: Link;
  consumed: () => void;
  notify: (message: string) => void;
};

export function Discover({ open, link, consumed, notify }: Props) {
  const [query, setQuery] = useState("");
  const [category, setCategory] = useState("");
  const [revision, refresh] = useState(0);
  const [listing, setListing] = useState<Listing>();
  const [home, setHome] = useState("");
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState("");
  const [selected, select] = useState<CatalogApp>();
  const [busy, setBusy] = useState(false);
  const [operationError, setOperationError] = useState("");

  useEffect(() => {
    let active = true;
    async function load() {
      setLoading(true);
      setError("");
      try {
        const [result, root] = await Promise.all([
          invoke<Listing>("catalog_list", { refresh: revision > 0 }),
          invoke<string>("home_dir"),
        ]);
        if (!active) return;
        setHome(root);
        setListing(result);
        setCategory(old => result.apps.some(app => app.category === old) ? old : "");
        setLoading(false);
        // 先展示目录，再按本机清单检查更新，避免一次发出大量 GitHub 请求。
        for (const app of result.apps) {
          if (!active) return;
          if (app.status !== "installed") continue;
          try {
            const available = await invoke<boolean>("catalog_update_available", { id: app.id });
            if (active && available) setListing(old => old && ({
              ...old, apps: old.apps.map(a => a.id === app.id ? { ...a, status: "updatable" } : a),
            }));
          } catch (e) {
            console.error(app.id, e);
          }
        }
      } catch (e) {
        if (active) { setError(String(e)); setLoading(false); }
      }
    }
    void load();
    return () => { active = false; };
  }, [revision]);

  const [installed, setInstalled] = useState("");
  useEffect(() => {
    if (!link || !listing || loading || error || selected || installed) return;
    const result = decide(link, listing, []);
    consumed();
    if (result.kind === "message") notify(result.text);
    if (result.kind === "installed") setInstalled(result.id);
    if (result.kind === "confirm") {
      setOperationError("");
      select(result.app);
    }
  }, [link, listing, loading, error, selected, installed, consumed, notify]);

  async function apply(app: CatalogApp) {
    setBusy(true);
    setOperationError("");
    try {
      const changed = app.status === "updatable"
        ? await invoke<boolean>("update", { id: app.id })
        : await invoke<void>("catalog_install", { id: app.id, repo: app.repo, manifestSha256: app.manifest_sha256 });
      open(app.id, app.name + " · " + (changed === false ? t("latest") : statusLabel(app.status) + t("done")));
    } catch (e) {
      setOperationError(String(e));
      setBusy(false);
    }
  }

  const apps = listing?.apps ?? [];
  const categories = Array.from(new Set(apps.flatMap(a => a.category ? [a.category] : [])));
  const visible = filterCatalog(apps, query, category);
  const reload = () => refresh(n => n + 1);
  const updating = selected?.status === "updatable";
  const separator = home.includes("\\") ? "\\" : "/";

  return <div className="discover">
    <header>
      <h1>{t("discover")}</h1>
      <div className="search"><Search16Regular/>
        <input type="search" value={query} aria-label={t("search")} placeholder={t("search")}
          onChange={e => setQuery(e.target.value)}/>
      </div>
      <button onClick={reload} disabled={loading}>
        {loading ? <Spinner size="tiny"/> : <ArrowClockwise16Regular/>}{t("refreshCatalog")}
      </button>
    </header>
    {listing?.stale && <p role="status">{t("staleCatalog")}</p>}
    {listing?.errors.map(e => <p key={e.folder} role="alert">{e.folder} · {e.reason}</p>)}
    {error ? <div className="empty"><CompassNorthwest20Regular/><h2>{t("noCatalog")}</h2>
      <p role="alert">{error}</p><button onClick={reload}>{t("retry")}</button>
    </div> : !listing ? <div className="empty"><Spinner label={t("loading")}/></div> : <>
      <div className="tabs" role="group" aria-label={t("category")}>
        {["", ...categories].map(name => <button key={name} aria-pressed={name === category}
          onClick={() => setCategory(name)}>{name || t("allCategories")}</button>)}
      </div>
      {!visible.length && <div className="empty"><CompassNorthwest20Regular/>
        {t(apps.length ? "none" : "emptyCatalog")}</div>}
      <div className="catalog-grid">
        {visible.map(app => <article key={app.id}>
          <div className="identity"><Icon app={app}/><div>
            <h2>{app.name}</h2><small>{app.category || t("uncategorized")}</small>
          </div></div>
          <p>{app.description}</p>
          <footer><span title={app.repo}>{app.repo}</span>
            <button className={app.status === "installed" ? undefined : "primary"}
              disabled={loading || app.status === "installed"} onClick={() => {
                setOperationError("");
                select(app);
                if (app.status === "updatable") void apply(app);
              }}>{statusLabel(app.status)}</button>
          </footer>
        </article>)}
      </div>
    </>}
    {installed && <dialog ref={el => { if (el && !el.open) el.showModal(); }}
      aria-labelledby="installed-title" onCancel={() => setInstalled("")}>
      <h2 id="installed-title">{t("alreadyInstalled")} · {installed}</h2>
      <footer>
        <button onClick={() => setInstalled("")}>{t("cancel")}</button>
        <button className="primary" onClick={() => open(installed, "")}>{t("open")}</button>
      </footer>
    </dialog>}
    {selected && <dialog ref={el => { if (el && !el.open) el.showModal(); }}
      aria-labelledby="catalog-title" onCancel={e => { e.preventDefault(); if (!busy) select(undefined); }}>
      <h2 id="catalog-title">{t(updating ? "update" : "confirmInstall")} · {selected.name}</h2>
      {!updating && <>
        <p>{t("installFrom")} <strong>{selected.repo}</strong> {t("latestRelease")}</p>
        <p>{t("installTo")}<br/><code>{[home.replace(/[\\/]$/, ""), "apps", selected.id].join(separator)}</code></p>
      </>}
      {busy && <div role="status"><Spinner size="tiny" label={t(updating ? "updating" : "installing")}/></div>}
      {operationError && <p role="alert">{operationError}</p>}
      <footer>
        <button disabled={busy} onClick={() => select(undefined)}>{t("cancel")}</button>
        <button className="primary" disabled={busy} onClick={() => apply(selected)}>
          {t(updating ? "retry" : "confirmInstall")}
        </button>
      </footer>
    </dialog>}
  </div>;
}
