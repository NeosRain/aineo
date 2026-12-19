import { runState } from "./runState";
import { useEffect, useState } from "react";
import { getVersion } from "@tauri-apps/api/app";
import { invoke } from "@tauri-apps/api/core";
import {
  Add20Regular, Apps20Regular, Bot20Regular, CompassNorthwest20Regular,
  Grid20Regular, Library20Regular, List20Regular, Search16Regular, Settings20Regular,
} from "@fluentui/react-icons";
import { AddDialog } from "./AddDialog";
import { Detail, Icon, RunButton, Status, type Action } from "./Detail";
import { filterApps, groupByTags, loadViewMode, saveViewMode, sourceLabel, type AppView } from "./model/apps";
import { t } from "./i18n";
import "./style.css";

const pages = { library: Library20Regular, discover: CompassNorthwest20Regular,
  agent: Bot20Regular, settings: Settings20Regular };
const modes = { card: Apps20Regular, grid: Grid20Regular, list: List20Regular };
type Page = keyof typeof pages;
type ListView = { apps: AppView[]; errors: { folder: string; reason: string }[] };

function Settings() {
  const [info, setInfo] = useState<string[]>([]);
  const [error, setError] = useState("");
  useEffect(() => {
    Promise.all([invoke<string>("home_dir"), getVersion()]).then(setInfo).catch(e => setError(String(e)));
  }, []);
  return <><h1>{t("settings")}</h1>
    {error ? <p role="alert">{error}</p> : <dl>
      <dt>{t("root")}</dt><dd>{info[0]}</dd><dt>{t("version")}</dt><dd>{info[1]}</dd>
    </dl>}</>;
}

export function App() {
  const [page, setPage] = useState<Page>("library");
  const [mode, setMode] = useState(() => loadViewMode());
  const [query, setQuery] = useState("");
  const [view, setView] = useState<ListView>();
  const [error, setError] = useState("");
  const [selected, select] = useState("");
  const [adding, setAdding] = useState(false);
  const [busy, setBusy] = useState("");
  const [revision, refresh] = useState(0);
  const [toast, notify] = useState("");
  const PageIcon = pages[page];

  useEffect(() => {
    if (!toast) return;
    const timer = setTimeout(() => notify(""), 4200);
    return () => clearTimeout(timer);
  }, [toast]);

  useEffect(() => {
    if (page !== "library") return;
    let active = true;
    let timer: number;
    async function read() {
      try {
        const result = await runState<ListView>("list");
        if (active) { setView(result); setError(""); }
      } catch (e) {
        if (active) setError(String(e));
      } finally {
        if (active) timer = window.setTimeout(read, 3000);
      }
    }
    read();
    return () => { active = false; clearTimeout(timer); };
  }, [revision, page]);

  const act: Action = async (app, action) => {
    const remove = action === "uninstall" || action === "purge";
    setBusy(app.id);
    try {
      const result = action === "launch" || action === "stop"
        ? await runState(action, app.id)
        : await invoke(remove ? "uninstall" : action, { id: app.id, purge: action === "purge" });
      if (remove) select(id => id === app.id ? "" : id);
      notify(app.name + " · " + (result === false ? t("latest") : t(action) + t("done")));
    } catch (e) {
      notify(t(action) + t("failure") + " · " + String(e));
    } finally {
      setBusy("");
      refresh(n => n + 1);
    }
  };

  const apps = view?.apps ?? [];
  const filtered = filterApps(apps, query);
  return <div className={selected ? "shell split" : "shell"}>
    <nav>{(Object.keys(pages) as Page[]).map(key => {
      const Glyph = pages[key];
      return <button key={key} title={t(key)} aria-current={page === key}
        onClick={() => { setPage(key); select(""); }}>
        <Glyph/><span>{t(key)}</span>
      </button>;
    })}</nav>
    <main>
      {page === "settings" ? <Settings/> : page !== "library" ?
        <div className="empty"><PageIcon/><h2>{t(page)}</h2>{t("soon")}</div> : <>
        <header>
          <h1>{t("library")} <small>{apps.length} {t("count")}</small></h1>
          <label className="search"><Search16Regular/><input type="search" placeholder={t("search")}
            aria-label={t("search")} value={query} onChange={e => setQuery(e.target.value)}/></label>
          <div className="modes">{(Object.keys(modes) as (keyof typeof modes)[]).map(key => {
            const Glyph = modes[key];
            return <button key={key} title={t(key)} aria-pressed={mode === key}
              onClick={() => { setMode(key); saveViewMode(key); }}><Glyph/></button>;
          })}</div>
          <button className="primary" onClick={() => setAdding(true)}><Add20Regular/>{t("add")}</button>
        </header>
        {error && <p role="alert">{error}</p>}
        {view?.errors.map(({ folder, reason }) => <p role="alert" key={folder}>{folder} · {reason}</p>)}
        {!filtered.length && !error && <div className="empty"><Library20Regular/>
          {t(!view ? "loading" : query ? "none" : "empty")}</div>}
        {groupByTags(filtered).map(({ tag, apps }) => <section key={tag}>
          <h3>{tag} <small>{apps.length}</small></h3>
          <div className={mode}>{apps.map(app => <article key={app.id} aria-current={selected === app.id}>
            <button className="item" onClick={() => select(app.id)} title={app.name}>
              <Icon app={app}/>
              <span className="summary">
                <strong>{app.name}</strong>
                {mode === "card" && <span className="description">{app.description}</span>}
                {mode !== "grid" && <span className="badges">
                  <span className={app.source}>{sourceLabel(app.source)}</span>
                  {app.version && <span title={app.version}>{app.version}</span>}
                  {(app.running || mode === "list") && <Status running={app.running}/>}
                </span>}
              </span>
            </button>
            {mode !== "grid" && <RunButton app={app} busy={!!busy} act={act}/>}
          </article>)}</div>
        </section>)}
      </>}
    </main>
    {selected && <Detail key={selected} id={selected} close={() => select("")} act={act}
      running={apps.find(app => app.id === selected)?.running} revision={revision}
      busy={!!busy} notify={notify}/>}
    {adding && <AddDialog close={added => {
      setAdding(false);
      if (added) { refresh(n => n + 1); notify(t("installed")); setQuery(""); select(""); }
    }}/>}
    {toast && <div className="toast" role="status">{toast}</div>}
  </div>;
}
