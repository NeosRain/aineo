import { runState } from "./runState";
import { useEffect, useState } from "react";
import { getVersion } from "@tauri-apps/api/app";
import { SpinButton } from "@fluentui/react-components";
import { parseValue, validBackupKeep } from "./model/settings";
import { invoke } from "@tauri-apps/api/core";
import {
  Add20Regular, Apps20Regular, Bot20Regular, CompassNorthwest20Regular,
  Grid20Regular, Library20Regular, List20Regular, Search16Regular, Settings20Regular,
} from "@fluentui/react-icons";
import { ApiConnections } from "./ApiConnections";
import { AddDialog } from "./AddDialog";
import { Teardown } from "./Migration";
import { Detail, Icon, RunButton, Status, type Action } from "./Detail";
import { filterApps, groupByCategory, groupByTags, iconButtonProps, loadViewMode, saveViewMode, sourceLabel, type AppView } from "./model/apps";
import { t } from "./i18n";
import "./style.css";

const pages = { library: Library20Regular, discover: CompassNorthwest20Regular,
  agent: Bot20Regular, settings: Settings20Regular };
const modes = { card: Apps20Regular, grid: Grid20Regular, list: List20Regular };
type Page = keyof typeof pages;
type ListView = { apps: AppView[]; errors: { folder: string; reason: string }[] };

type Prefs = { categories: string[]; backup_keep: number };

function Settings({ notify }: { notify: (message: string) => void }) {
  const [info, setInfo] = useState<string[]>([]);
  const [error, setError] = useState("");
  const [prefs, setPrefs] = useState<Prefs>();
  const [prefError, setPrefError] = useState("");
  const [saving, setSaving] = useState(false);
  useEffect(() => {
    Promise.all([invoke<string>("home_dir"), getVersion()]).then(setInfo).catch(e => setError(String(e)));
    invoke<Prefs>("get_prefs").then(setPrefs).catch(e => setPrefError(String(e)));
  }, []);

  async function editCategories(action: string, name: string, newName?: string, to?: number) {
    setSaving(true);
    setPrefError("");
    try {
      setPrefs(await invoke<Prefs>("edit_categories", { action, name, newName, to }));
      return true;
    } catch (e) {
      setPrefError(String(e));
      try { setPrefs(await invoke<Prefs>("get_prefs")); }
      catch (err) { notify(String(err)); }
      return false;
    } finally {
      setSaving(false);
    }
  }

  async function save(input: string) {
    const backupKeep = parseValue("number", input);
    if (typeof backupKeep !== "number" || !validBackupKeep(backupKeep)) {
      setPrefError(t("backupRange"));
      return;
    }
    setPrefError("");
    if (saving || prefs?.backup_keep === backupKeep) return;
    setSaving(true);
    try {
      setPrefs(await invoke<Prefs>("set_prefs", { backupKeep }));
    } catch (e) {
      setPrefError(String(e));
    } finally {
      setSaving(false);
    }
  }

  return <div className="preferences"><h1>{t("settings")}</h1>
    <section><h3>{t("backups")}</h3>
      <div className="setting-row">
        <div className="setting-label">{t("backupKeep")}
          <div className="setting-help">{t("backupHint")}</div>
        </div>
        {prefs && <SpinButton aria-label={t("backupKeep")} min={1} max={100} disabled={saving}
          value={prefs.backup_keep} onChange={(_, data) => save(data.displayValue ?? String(data.value))}/>}
        {prefError && <div role="alert">{prefError}</div>}
      </div>
    </section>
    {prefs && <section><h3>{t("category")}</h3>
      {prefs.categories.map((name, i) => <form className="metadata" key={name} onSubmit={e => {
        e.preventDefault();
        const next = String(new FormData(e.currentTarget).get("name")).trim();
        if (next !== name) void editCategories("rename", name, next);
      }}>
        <input name="name" required aria-label={name} defaultValue={name} disabled={saving}/>
        <button disabled={saving}>{t("renameCategory")}</button>
        <button type="button" disabled={saving || !i} aria-label={t("up") + name}
          onClick={() => editCategories("move", name, undefined, i - 1)}>↑</button>
        <button type="button" disabled={saving || i === prefs.categories.length - 1} aria-label={t("down") + name}
          onClick={() => editCategories("move", name, undefined, i + 1)}>↓</button>
        <button type="button" disabled={saving} onClick={() => editCategories("remove", name)}>{t("deleteCategory")}</button>
      </form>)}
      <form className="metadata" onSubmit={async e => {
        e.preventDefault();
        const form = e.currentTarget;
        if (await editCategories("add", String(new FormData(form).get("name")).trim())) form.reset();
      }}>
        <input name="name" required aria-label={t("newCategory")} placeholder={t("newCategory")} disabled={saving}/>
        <button className="primary" disabled={saving}>{t("addCategory")}</button>
      </form>
    </section>}
    {error ? <p role="alert">{error}</p> : <dl>
      <dt>{t("root")}</dt><dd>{info[0]} <button disabled={!info[0]}
        onClick={() => invoke("open_home").catch(e => notify(String(e)))}>{t("openRoot")}</button></dd>
      <dt>{t("version")}</dt><dd>{info[1]}</dd>
    </dl>}
    <ApiConnections/>
    <section><h3>{t("tray")}</h3></section>
    <section><h3>{t("autostart")}</h3></section>
    <Teardown notify={notify}/>
  </div>;
}

export function App() {
  const [page, setPage] = useState<Page>("library");
  const [mode, setMode] = useState(() => loadViewMode());
  const [categories, setCategories] = useState<string[]>([]);
  const [byTags, setByTags] = useState(false);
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
    invoke<Prefs>("get_prefs").then(p => { if (active) setCategories(p.categories); })
      .catch(e => { if (active) notify(String(e)); });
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
      if (action === "restart") await runState("stop", app.id);
      const result = action === "launch" || action === "stop" || action === "restart"
        ? await runState(action === "restart" ? "launch" : action, app.id)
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
      return <button key={key} {...iconButtonProps(key)} aria-current={page === key}
        onClick={() => { setPage(key); select(""); }}>
        <Glyph/><span>{t(key)}</span>
      </button>;
    })}</nav>
    <main>
      {page === "settings" ? <Settings notify={notify}/> : page !== "library" ?
        <div className="empty"><PageIcon/><h2>{t(page)}</h2>{t("soon")}</div> : <>
        <header>
          <h1>{t("library")} <small>{apps.length} {t("count")}</small></h1>
          <label className="search"><Search16Regular/><input type="search" placeholder={t("search")}
            aria-label={t("search")} value={query} onChange={e => setQuery(e.target.value)}/></label>
          <select aria-label={t("grouping")} value={byTags ? "tags" : "category"}
            onChange={e => setByTags(e.target.value === "tags")}>
            <option value="category">{t("byCategory")}</option>
            <option value="tags">{t("byTags")}</option>
          </select>
          <div className="modes">{(Object.keys(modes) as (keyof typeof modes)[]).map(key => {
            const Glyph = modes[key];
            return <button key={key} {...iconButtonProps(key)} aria-pressed={mode === key}
              onClick={() => { setMode(key); saveViewMode(key); }}><Glyph/></button>;
          })}</div>
          <button className="primary" onClick={() => setAdding(true)}><Add20Regular/>{t("add")}</button>
        </header>
        {error && <p role="alert">{error}</p>}
        {view?.errors.map(({ folder, reason }) => <p role="alert" key={folder}>{folder} · {reason}</p>)}
        {!filtered.length && !error && <div className="empty"><Library20Regular/>
          {t(!view ? "loading" : query ? "none" : "empty")}</div>}
        {(byTags ? groupByTags(filtered) : groupByCategory(filtered, categories)).map(({ tag, apps }, i) => <section key={i + tag}>
          <h3>{tag} <small>{apps.length}</small></h3>
          <div className={mode}>{apps.map(app => <article key={app.id} aria-current={selected === app.id}>
            <button className="item" onClick={() => select(app.id)} title={app.name}>
              <Icon app={app}/>
              <span className="summary">
                <strong>{app.name}</strong>
                {mode === "card" && <span className="description">{app.description}</span>}
                {mode !== "grid" && <span className={app.external ? "badges external" : "badges"}>
                  <span className={app.source}>{sourceLabel(app.source)}</span>
                  {app.version && <span title={app.version}>{app.version}</span>}
                  {(app.running || mode === "list") && <Status app={app}/>}
                </span>}
              </span>
            </button>
            {mode !== "grid" && <RunButton app={app} busy={!!busy} act={act}/>}
          </article>)}</div>
        </section>)}
      </>}
    </main>
    {selected && <Detail categories={categories} changed={() => refresh(n => n + 1)} key={selected} id={selected} close={() => select("")} act={act}
      running={apps.find(app => app.id === selected)?.running} revision={revision}
      busy={!!busy} notify={notify}/>}
    {adding && <AddDialog close={added => {
      setAdding(false);
      if (added) { refresh(n => n + 1); notify(t("installed")); setQuery(""); select(""); }
    }}/>}
    {toast && <div className="toast" role="status">{toast}</div>}
  </div>;
}
