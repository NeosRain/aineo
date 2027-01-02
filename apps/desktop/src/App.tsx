import type { Takeover } from "./model/settings";
import { poll } from "./poll";
import { runState } from "./runState";
import { Activity, useEffect, useRef, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import type { ThemePreference } from "./model/theme";
import { getVersion } from "@tauri-apps/api/app";
import { Badge, SpinButton, Switch } from "@fluentui/react-components";
import { parseValue, validBackupKeep } from "./model/settings";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import {
  Home20Regular, Board20Regular, Box20Regular, Phone20Regular,
  Add20Regular, Bot20Regular, ChatMultiple20Regular, CompassNorthwest20Regular, FolderAdd20Regular,
  Tag16Regular, Keyboard20Regular, Library20Regular, Search16Regular, Settings20Regular, BookOpen20Regular,
} from "@fluentui/react-icons";
import { decide, type Link } from "./model/link";
import { ProfileImport } from "./Profiles";
import { Discover } from "./Discover";
import { ActivityPage } from "./Activity";
import { Messages } from "./Messages";
import { Hotkeys } from "./Hotkeys";
import { ApiConnections } from "./ApiConnections";
import { AddDialog } from "./AddDialog";
import { FolderDialog, FolderHeader, useLibraryFolders } from "./LibraryFolders";
import { Teardown } from "./Migration";
import { Detail, Icon, type Action } from "./Detail";
import { SettingsSync } from "./SettingsRows";
import { SearchResults, useSearchSettings } from "./SearchResults";
import { changeQuery, choose, searchLibrary, type SearchState } from "./model/search";
import { iconButtonProps, listStatus, type AppView, type LibraryFolder } from "./model/apps";
import { resultMessage, updateTarget, type UpdateReport, type UpdateResult } from "./model/updates";
import { t } from "./i18n";
import "./style.css";
import { ProjectHub } from "./ProjectHub";
import { AndroidDesk } from "./AndroidDesk";

const pages = { home: Home20Regular, library: Library20Regular, projects: Board20Regular,
  experience: BookOpen20Regular, messages: ChatMultiple20Regular, resources: Box20Regular, android: Phone20Regular, discover: CompassNorthwest20Regular, hotkeys: Keyboard20Regular,
  agent: Bot20Regular, settings: Settings20Regular };
type Page = keyof typeof pages;
type ListView = { apps: AppView[]; errors: { folder: string; reason: string }[] };

export type Prefs = { catalog_url: string; categories: string[]; backup_keep: number; theme: ThemePreference;
  auto_update_check: boolean; close_to_tray: boolean; start_with_windows: boolean };
type Preferences = { prefs?: Prefs; setPrefs: (prefs: Prefs) => void };
type Notice = { notify: (message: string) => void };

function Titlebar({ notify }: Notice) {
  async function run(action: "minimize" | "toggleMaximize" | "close") {
    try {
      await getCurrentWindow()[action]();
    } catch (e) {
      notify(t(action) + t("failure") + " · " + String(e));
    }
  }
  // Tauri 处理拖动区域的双击最大化，按钮不参与拖动。
  return <header className="titlebar" data-tauri-drag-region="deep">
    <span className="logo" aria-hidden>N</span>NeoFlow
    <div className="captions" data-tauri-drag-region="false">
      <button {...iconButtonProps("minimize")} onClick={() => run("minimize")}>&#xE921;</button>
      <button {...iconButtonProps("toggleMaximize")} onClick={() => run("toggleMaximize")}>&#xE922;</button>
      <button {...iconButtonProps("close")} onClick={() => run("close")}>&#xE8BB;</button>
    </div>
  </header>;
}

function Settings({ notify, prefs, setPrefs, report, checking, check }: Notice & Preferences & {
  report?: UpdateReport; checking: boolean; check: () => void;
}) {
  const [updating, setUpdating] = useState(false);
  async function updateSelf() {
    setUpdating(true);
    try { await invoke("start_self_update"); }
    catch (e) { setUpdating(false); notify(t("selfUpdateFailed") + String(e)); }
  }
  const [info, setInfo] = useState<string[]>([]);
  const [error, setError] = useState("");
  const [prefError, setPrefError] = useState("");
  const [saving, setSaving] = useState(false);
  useEffect(() => {
    Promise.all([invoke<string>("home_dir"), getVersion()]).then(setInfo).catch(e => setError(String(e)));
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
    await savePreference({ backupKeep });
  }

  async function savePreference(args: { theme: ThemePreference } | { backupKeep: number }
    | { autoUpdateCheck: boolean } | { catalogUrl: string } | { closeToTray: boolean; startWithWindows: boolean }) {
    const command = "autoUpdateCheck" in args ? "set_auto_update_check"
      : "catalogUrl" in args ? "set_catalog_url"
      : "theme" in args ? "set_theme" : "backupKeep" in args ? "set_prefs" : "set_tray_prefs";
    setPrefError("");
    setSaving(true);
    try {
      setPrefs(await invoke<Prefs>(command, args));
      if ("catalogUrl" in args) notify(t("catalogSaved"));
    } catch (e) {
      setPrefError(String(e));
    } finally {
      setSaving(false);
    }
  }

  return <div className="preferences"><h1>{t("settings")}</h1>
    <section><h3>{t("appearance")}</h3>
      {prefs && <div className="setting-row appearance" role="radiogroup" aria-label={t("appearance")}>
        {(["system", "light", "dark"] as const).map(theme => <label key={theme}>
          <input type="radio" name="theme" value={theme} checked={prefs.theme === theme} disabled={saving}
            onChange={() => savePreference({ theme })}/>{t(theme)}
        </label>)}
      </div>}
    </section>
    {prefs && <section><h3>{t("tray")}</h3>
      <div className="setting-row">
        <div className="setting-label">{t("closeToTray")}</div>
        <Switch aria-label={t("closeToTray")} checked={prefs.close_to_tray} disabled={saving}
          onChange={(_, data) => savePreference({ closeToTray: data.checked, startWithWindows: prefs.start_with_windows })}/>
      </div>
      <div className="setting-row">
        <div className="setting-label">{t("startWithWindows")}</div>
        <Switch aria-label={t("startWithWindows")} checked={prefs.start_with_windows} disabled={saving}
          onChange={(_, data) => savePreference({ closeToTray: prefs.close_to_tray, startWithWindows: data.checked })}/>
      </div>
    </section>}
    {prefs && <section><h3>{t("catalog")}</h3>
      <div className="setting-help">{t("catalogHint")}</div>
      <form className="metadata catalog-url" key={prefs.catalog_url} onSubmit={e => {
        e.preventDefault();
        const catalogUrl = String(new FormData(e.currentTarget).get("url")).trim();
        void savePreference({ catalogUrl });
      }}>
        <input name="url" type="url" aria-label={t("catalogUrl")} required defaultValue={prefs.catalog_url} disabled={saving}/>
        <button disabled={saving}>{t("save")}</button>
      </form>
    </section>}
    {prefError && <div role="alert">{prefError}</div>}
    <section><h3>{t("backups")}</h3>
      <div className="setting-row">
        <div className="setting-label">{t("backupKeep")}
          <div className="setting-help">{t("backupHint")}</div>
        </div>
        {prefs && <SpinButton aria-label={t("backupKeep")} min={1} max={100} disabled={saving}
          value={prefs.backup_keep} onChange={(_, data) => save(data.displayValue ?? String(data.value))}/>}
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
    <section><h3>{t("about")}</h3>
      {prefs && <div className="setting-row">
        <div className="setting-label">{t("autoUpdateCheck")}</div>
        <Switch aria-label={t("autoUpdateCheck")} checked={prefs.auto_update_check} disabled={saving}
          onChange={(_, data) => savePreference({ autoUpdateCheck: data.checked })}/>
      </div>}
      <div className="setting-row">
        <div className="setting-label">NeoFlow {info[1]}{report?.aineo && <> → {report.aineo.latest}
          <div className="setting-help">{t("selfUpdateHint")}</div></>}
        </div>
        <button disabled={checking || updating} onClick={check}>{t(checking ? "checkingUpdates" : "checkUpdates")}</button>
        {report?.aineo && <button className="primary" disabled={checking || updating}
          onClick={updateSelf}>{t(updating ? "updating" : "selfUpdate")}</button>}
      </div>
    </section>
    {error ? <p role="alert">{error}</p> : <dl>
      <dt>{t("root")}</dt><dd>{info[0]} <button disabled={!info[0]}
        onClick={() => invoke("open_home").catch(e => notify(String(e)))}>{t("openRoot")}</button></dd>
    </dl>}
    <ApiConnections/>
    <Teardown notify={notify}/>
  </div>;
}

export function App({ prefs, setPrefs, themeError }: Preferences & { themeError: string }) {
  const [dropped, setDropped] = useState<string>();
  const [activityApp, setActivityApp] = useState("");
  const [page, setPage] = useState<Page>("home");
  const [hubFocus, setHubFocus] = useState("");
  const categories = prefs?.categories ?? [];
  const library = useLibraryFolders();
  const [editingFolder, setEditingFolder] = useState<LibraryFolder | "new">();
  const [byTags, setByTags] = useState(false);
  const [search, setSearch] = useState<SearchState>({ query: "", current: null });
  const { query, current } = search;
  function setQuery(value: string) {
    setSearch(old => changeQuery(old, value));
  }
  function select(id: string | null) {
    setSearch(old => ({ query: old.query, current: id }));
  }
  function pick(id: string | null, detail = false) {
    setSearch(old => choose(old, id, detail));
  }
  const [view, setView] = useState<ListView>();
  const [error, setError] = useState("");
  const [loadError, setLoadError] = useState("");
  const [adding, setAdding] = useState(false);
  const [busy, setBusy] = useState<Record<string, Parameters<Action>[1]>>({});
  const [revision, refresh] = useState(0);
  const [takeover, setTakeover] = useState<Takeover>();
  const [toast, notify] = useState("");
  const [installLink, setInstallLink] = useState<Link>();
  const [report, setReport] = useState<UpdateReport>();
  const [checking, setChecking] = useState(false);
  const started = useRef(false);

  async function checkUpdates(refresh: boolean) {
    setChecking(true);
    try {
      const result = await invoke<UpdateReport>("check_updates", { refresh });
      setReport(result);
      if (refresh) {
        const count = result.apps.length + Number(!!result.aineo);
        notify(result.error ?? (count ? t("updateCount").replace("{count}", String(count)) : t("latest")));
      }
    } catch (e) {
      if (refresh) notify(String(e));
      else console.error(e);
    } finally { setChecking(false); }
  }

  useEffect(() => {
    if (!isTauri() || started.current) return;
    started.current = true;
    invoke<UpdateResult | null>("take_update_result").then(result => {
      if (result) notify(resultMessage(result));
    }).catch(e => notify(String(e)));
    void checkUpdates(false);
  }, []);

  useEffect(() => {
    if (page !== "discover") setInstallLink(undefined);
  }, [page]);

  useEffect(() => {
    if (!isTauri()) return;
    function showDetail(id: string) {
      setPage("library");
      setQuery("");
      setView(undefined);
      select(id);
      refresh(n => n + 1);
    }
    let active = true;
    async function handle(link: Link) {
      if (link.kind === "install") {
        setInstallLink(link);
        setPage("discover");
        return;
      }
      const registered = link.kind === "open" ? (await runState<ListView>("list")).apps.map(app => app.id) : [];
      if (!active) return;
      const result = decide(link, undefined, registered);
      if (result.kind === "detail") showDetail(result.id);
      if (result.kind === "message") notify(result.text);
    }
    const links = listen<Link>("link", e => {
      if (active) handle(e.payload).catch(e => notify(String(e)));
    });
    links.then(async () => {
      if (!active) return;
      const pending = await invoke<Link[]>("take_pending_link");
      for (const link of pending) if (active) await handle(link);
    }).catch(e => notify(String(e)));
    const subscriptions = [
      links,
      listen<{ Ok: string } | { Err: string }>("profile-drop", ({ payload }) => {
        if ("Err" in payload) notify(payload.Err);
        else setDropped(payload.Ok);
      }),
      listen<string>("tray-error", e => notify(e.payload)),
      listen("tray-changed", () => refresh(n => n + 1)),
      listen<string>("tray-detail", e => showDetail(e.payload)),
      listen<[string, string, string]>("tray-takeover", e => {
        const [id, key, message] = e.payload;
        setTakeover({ id, key, message });
        showDetail(id);
      }),
    ];
    for (const subscription of subscriptions) subscription.catch(e => notify(String(e)));
    return () => {
      active = false;
      for (const subscription of subscriptions) {
        subscription.then(unlisten => unlisten()).catch(e => console.error(e));
      }
    };
  }, []);

  useEffect(() => {
    if (!toast) return;
    const timer = setTimeout(() => notify(""), 4200);
    return () => clearTimeout(timer);
  }, [toast]);

  useEffect(() => {
    if (themeError) notify(themeError);
  }, [themeError]);

  useEffect(() => {
    let active = true;
    invoke<Prefs>("get_prefs").then(p => {
      if (active) { setPrefs(p); setLoadError(""); }
    }).catch(e => { if (active) setLoadError(String(e)); });
    return () => { active = false; };
  }, [page, revision, setPrefs]);

  useEffect(() => {
    if (page === "settings" || page === "messages" || page === "discover") return;
    let active = true;
    const stop = poll(async () => {
      try {
        const result = await runState<ListView>("list");
        if (active) { setView(result); setError(""); }
      } catch (e) {
        if (active) setError(String(e));
      }
      return page === "library" || page === "home" ? 3000 : undefined;
    });
    return () => { active = false; stop(); };
  }, [revision, page]);

  const perform: Action = async (app, action) => {
    const remove = action === "uninstall" || action === "purge";
    // 打开界面最多等 30 秒，只锁住当前软件，其他软件照常可用。
    setBusy(old => ({ ...old, [app.id]: action }));
    try {
      if (action === "restart") await runState("stop", app.id);
      const result = action === "launch" || action === "stop" || action === "restart"
        ? await runState(action === "restart" ? "launch" : action, app.id)
        : await invoke(remove ? "uninstall" : action, remove
          ? { id: app.id, purge: action === "purge" }
          : { id: app.id });
      if (remove || action === "update") {
        setReport(old => old && { ...old, apps: old.apps.filter(item => item.id !== app.id) });
      }
      if (remove) setView(old => old && { ...old, apps: old.apps.filter(item => item.id !== app.id) });
      notify(app.name + " · " + (result === false ? t("latest") : t(action) + t("done")));
      return true;
    } catch (e) {
      notify(t(action) + t("failure") + " · " + String(e));
      return false;
    } finally {
      setBusy(({ [app.id]: _, ...rest }) => rest);
      refresh(n => n + 1);
    }
  };

  const apps = view?.apps ?? [];
  const searching = !!query.trim();
  const settings = useSearchSettings(apps, searching && page === "library", revision);
  const results = searchLibrary(apps, settings.data, search, categories, byTags, library.folders);
  const { groups, selected, counts, kind, total } = results;
  useEffect(() => {
    if (view && prefs && page === "library" && !searching && current !== selected) select(selected);
  }, [prefs, page, selected, view, searching, current]);

  const act: Action = async (app, action) => {
    const success = await perform(app, action);
    if (action === "restart") settings.restarted(app.id, success);
    return success;
  };

  return <div className="shell">
    <Titlebar notify={notify}/>
    <nav>{(Object.keys(pages) as Page[]).map(key => {
      const Glyph = pages[key];
      return <button key={key} {...iconButtonProps(key)} aria-current={page === key}
        onClick={() => { setActivityApp(""); setHubFocus(""); setPage(key); select(null); }}>
        <Glyph/><span>{t(key)}</span>
      </button>;
    })}</nav>
    <main className={page === "library" ? "library" : undefined}>
      {/* 保留未发送草稿和原目标。切走时 React 暂停该栏的轮询，不把草稿写入磁盘。 */}
      <Activity mode={page === "messages" ? "visible" : "hidden"}>
        <Messages notify={notify}/>
      </Activity>
      <Activity mode={page === "android" ? "visible" : "hidden"}>
        <AndroidDesk focus={hubFocus} notify={notify}/>
      </Activity>
      {page === "messages" || page === "android" ? null : page === "home" || page === "projects" || page === "resources" || page === "experience" ?
        <ProjectHub key={page + ":" + hubFocus} page={page} focus={hubFocus} apps={apps} error={error}
          act={act} busy={busy} notify={notify}
          navigate={(target, focus = "") => {
            setHubFocus(focus);
            if (target === "library") { setQuery(""); select(focus || null); }
            setPage(target);
          }}/> : page === "settings" ? <>
        {loadError && <p role="alert">{loadError}</p>}
        <Settings notify={notify} prefs={prefs} setPrefs={setPrefs} report={report}
          checking={checking} check={() => checkUpdates(true)}/>
      </> : page === "hotkeys" ?
        <Hotkeys apps={apps} restart={app => act(app, "restart")} notify={notify}/> : page === "agent" ?
        <>
        {error && <p role="alert">{error}</p>}
        <ActivityPage key={activityApp} initialApp={activityApp} apps={view?.apps ?? []}
          open={id => { setQuery(""); select(id); setPage("library"); }}/>
        </> : page === "discover" ?
        <Discover link={installLink} consumed={() => setInstallLink(undefined)} notify={notify} open={(id, message) => {
          setQuery("");
          setView(undefined);
          select(id);
          setPage("library");
          refresh(n => n + 1);
          notify(message);
        }}/> : <>
        <div className="sidebar">
          <div className="search"><Search16Regular/><input type="search" placeholder={t("searchLibrary")}
            aria-label={t("searchLibrary")} value={query} onChange={e => setQuery(e.target.value)}/>
            {!total && <button {...iconButtonProps("byTags")} aria-pressed={byTags}
              onClick={() => setByTags(!byTags)}><Tag16Regular/></button>}
          </div>
          <div className="groups">
            {loadError && <p role="alert">{loadError}</p>}
            {library.error && <p role="alert">{library.error}</p>}
            {error && <p role="alert">{error}</p>}
            {view?.errors.map(({ folder, reason }) => <p role="alert" key={folder}>{folder} · {reason}</p>)}
            {total > 0 && <button className="item" aria-current={kind === "all"} onClick={() => pick(null)}>
              <span className="icon all-results" aria-hidden><Search16Regular/></span>
              <span className="summary"><strong>{t("allResults")}</strong><small>{results.summary}</small></span>
            </button>}
            {groups.map(({ tag, apps, folder }, i) => {
              const expanded = !folder || !library.collapsed.has(tag);
              return <section key={folder ? "folder:" + tag : i + tag} className={folder ? "library-folder" : undefined}>
                {folder ? <FolderHeader name={tag} count={apps.length} expanded={expanded}
                  disabled={library.disabled} toggle={() => library.collapse(tag, expanded)}
                  manage={() => setEditingFolder(folder)}/> : !total && <h3>{tag}</h3>}
                {expanded && apps.map(app => <button key={app.id} className="item" aria-current={selected === app.id}
                  onClick={() => pick(app.id)} title={app.name}>
                  <Icon app={app}/>
                  <span className="summary">
                    <strong>{app.name}</strong>
                    {counts.has(app.id) ? <small>{t("matchCount").replace("{n}", String(counts.get(app.id)))}</small>
                      : <small className={app.running ? "running" : undefined}>{listStatus(app)}</small>}
                  </span>
                  {app.source === "github-release" && updateTarget(report?.apps ?? [], app.id, app.version) &&
                    <Badge size="small" appearance="tint" color="brand">{t("updateAvailable")}</Badge>}
                </button>)}
              </section>;
            })}
            {!total && kind === "detail" && results.errors.map(({ app, message }) =>
              <p key={app.id} role="alert">{app.name} · {message}</p>)}
          </div>
          <div className="library-actions">
            <button onClick={() => setAdding(true)}><Add20Regular/>{t("add")}</button>
            <button disabled={!view || library.disabled} onClick={() => setEditingFolder("new")}>
              <FolderAdd20Regular/>{t("newFolder")}
            </button>
          </div>
        </div>
        <SettingsSync value={settings.sync}>
          {kind === "all" || kind === "matches" || (kind === "empty" && results.errors.length > 0) ?
            <SearchResults view={results} open={id => pick(id, true)} busy={busy} notify={notify}
              takeover={takeover} setTakeover={setTakeover}
              pending={settings.pending} restart={app => act(app, "restart")}/>
            : kind === "detail" && selected ?
              <Detail library={library} updates={report?.apps ?? []} showActivity={() => { setActivityApp(selected); setPage("agent"); }}
                takeover={takeover} setTakeover={setTakeover} categories={categories} changed={() => refresh(n => n + 1)}
                key={selected} id={selected} act={act} running={apps.find(app => app.id === selected)?.running}
                opening={busy[selected] === "open_ui"} revision={revision} busy={selected in busy} notify={notify}/>
            : !error && <div className="empty"><Library20Regular/>
              {t(!view || kind === "loading" ? "loading" : searching ? "noSearchResults" : "empty")}</div>}
        </SettingsSync>
      </>}
    </main>
    {dropped !== undefined && <ProfileImport text={dropped} close={() => setDropped(undefined)}
      applied={(id, message) => {
        setQuery(""); setView(undefined); select(id); setPage("library");
        refresh(n => n + 1); notify(message);
      }}/>}
    {editingFolder && <FolderDialog apps={apps} library={library}
      folder={editingFolder === "new" ? undefined : editingFolder}
      close={() => setEditingFolder(undefined)} saved={() => {
        setEditingFolder(undefined);
        setByTags(false);
        setQuery("");
      }}/>}
    {adding && <AddDialog close={added => {
      setAdding(false);
      if (added) { refresh(n => n + 1); notify(t("installed")); setQuery(""); select(null); }
    }}/>}
    {toast && <div className="toast" role="status">{toast}</div>}
  </div>;
}
