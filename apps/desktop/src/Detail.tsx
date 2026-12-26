import type { Takeover } from "./model/settings";
import { runState } from "./runState";
import { lazy, Suspense, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Spinner, Switch, Menu, MenuTrigger, MenuPopover, MenuList, MenuItem } from "@fluentui/react-components";
import {
  Folder16Regular, MoreHorizontal20Regular, Open16Regular,
  Play16Regular, Stop16Regular,
} from "@fluentui/react-icons";
import { homepageLabel, iconButtonProps, iconColor, sourceLabel, statusLabel, type AppView } from "./model/apps";
import { updateTarget, type AppUpdate } from "./model/updates";
import { t } from "./i18n";
import { Profiles } from "./Profiles";
import { Migration } from "./Migration";
import { Timeline } from "./Activity";
import { AppApi } from "./AppApi";

const SoftwareSettings = lazy(() => import("./SoftwareSettings"));

type Removal = "uninstall" | "purge";
export type Action = (app: AppView, action: "open_ui" | "launch" | "stop" | "restart" | "update" | Removal) => Promise<boolean>;
type AppDetail = AppView & {
  tray: boolean; dir: string; program: string; args: string[]; cwd: string; logs: string[];
  source_location: { Url: string } | { Folder: string };
};

export function Icon({ app }: { app: Pick<AppView, "name" | "id"> }) {
  return <span aria-hidden className="icon" style={{ backgroundColor: iconColor(app.id) }}>
    {Array.from(app.name || app.id)[0]}
  </span>;
}

function RunButton({ app, act, busy }: { app: AppView; act: Action; busy: boolean }) {
  const action = app.running ? "stop" : "launch";
  return <button className={app.ui || app.running ? undefined : "primary"} {...iconButtonProps(action)}
    disabled={busy} onClick={() => act(app, action)}>
    {app.running ? <Stop16Regular/> : <Play16Regular/>}{t(action)}
  </button>;
}

function Logs({ text }: { text: string }) {
  const ref = useRef<HTMLPreElement>(null);
  const follow = useRef(true);
  useEffect(() => {
    if (ref.current && follow.current) ref.current.scrollTop = ref.current.scrollHeight;
  }, [text]);
  return <pre ref={ref} onScroll={({ currentTarget: el }) => {
    follow.current = el.scrollTop + el.clientHeight >= el.scrollHeight - 4;
  }}>{text || t("noLogs")}</pre>;
}

type FoldStatus = { folded: boolean; reason: string | null };

function FoldSwitch({ id, busy, running }: { id: string; busy: boolean; running: boolean }) {
  const [status, setStatus] = useState<FoldStatus>();
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState("");
  useEffect(() => {
    if (saving) return;
    let active = true;
    invoke<FoldStatus>("fold_status", { id }).then(result => {
      if (active) setStatus(result);
    }).catch(e => {
      if (active) setStatus({ folded: false, reason: String(e) });
    });
    return () => { active = false; };
  }, [id, running, saving]);

  async function save(on: boolean) {
    setSaving(true);
    setError("");
    try {
      await invoke("set_fold", { id, on });
      setStatus({ folded: on, reason: null });
    } catch (e) {
      setError(String(e));
    } finally {
      setSaving(false);
    }
  }

  return <section><h3>{t("tray")}</h3>
    <div className="panel setting-row">
      <div className="setting-label">{t("fold")}
        {status?.reason && <div className="setting-help">{status.reason}</div>}
      </div>
      <Switch aria-label={t("fold")} checked={status?.folded ?? false}
        disabled={busy || saving || !status || !!status.reason} onChange={(_, data) => save(data.checked)}/>
      {error && <div role="alert">{error}</div>}
    </div>
  </section>;
}

export function Detail({ updates, showActivity, takeover, setTakeover, categories, changed, id, busy, opening, act, running, revision, notify }: {
  updates: AppUpdate[];
  showActivity: () => void;
  takeover?: Takeover; setTakeover: (value?: Takeover) => void;
  categories: string[]; changed: () => void;
  id: string; busy: boolean; opening: boolean; act: Action;
  running?: boolean; revision: number; notify: (message: string) => void;
}) {
  const [app, setApp] = useState<AppDetail>();
  const [error, setError] = useState("");
  const [remove, confirm] = useState<Removal>();
  useEffect(() => {
    let active = true;
    let timer: number;
    async function read() {
      let again = running;
      try {
        const result = await runState<AppDetail>("detail", id);
        if (active) { setApp(result); setError(""); again = result.running; }
      } catch (e) {
        if (active) setError(String(e));
      } finally {
        if (active && again) timer = window.setTimeout(read, 2000);
      }
    }
    read();
    return () => { active = false; clearTimeout(timer); };
  }, [id, revision, running]);

  function open(source: boolean) {
    invoke("open_location", { id, source }).catch(e => notify(String(e)));
  }

  const [saving, setSaving] = useState(false);
  const [tag, setTag] = useState("");
  async function update(fields: { category: string | null } | { tags: string[] }) {
    setSaving(true);
    try {
      await invoke("tags" in fields ? "set_tags" : "set_category", { id, ...fields });
      setApp(current => current && { ...current, ...fields });
      if ("tags" in fields) setTag("");
      changed();
    } catch (e) { notify(String(e)); }
    finally { setSaving(false); }
  }
  const target = app?.source === "github-release" && updateTarget(updates, app.id, app.version);
  const homepage = homepageLabel(app?.homepage);
  const local = app?.source === "local";
  const copy = app?.source === "copy";
  const location = app && "Folder" in app.source_location ? app.source_location.Folder : app?.dir;
  const remote = app && "Url" in app.source_location ? app.source_location.Url : null;
  return <aside className="detail">
    {error && <p role="alert">{error}</p>}
    {!app ? !error && t("loading") : <>
      <div className="identity">
        <Icon app={app}/>
        <div>
          <h2>{app.name}</h2>
          <div className="setting-help">
            {app.category || t("uncategorized")} · {sourceLabel(app.source)} ·{" "}
            <span className={app.running ? "running" : undefined}>{statusLabel(app)}</span>
          </div>
        </div>
        {target && <button disabled={busy} onClick={() => act(app, "update")}>{t("updateTo")}{target}</button>}
        {app.ui && <button className="primary" disabled={busy} aria-busy={opening}
          onClick={() => act(app, "open_ui")}>
          {opening ? <Spinner size="tiny"/> : <Open16Regular/>}{t(opening ? "openingUi" : "open_ui")}
        </button>}
        <RunButton app={app} act={act} busy={busy}/>
        <Menu>
          <MenuTrigger disableButtonEnhancement>
            <button className="more" {...iconButtonProps("more")} disabled={busy}><MoreHorizontal20Regular/></button>
          </MenuTrigger>
          <MenuPopover><MenuList>
            {homepage && <MenuItem title={app.homepage ?? undefined}
              onClick={() => invoke("open_homepage", { id }).catch(e => notify(String(e)))}>
              {remote && remote !== app.homepage ? t("homepage") : homepage}
            </MenuItem>}
            {remote && remote !== app.homepage && <MenuItem title={remote} onClick={() => open(true)}>
              {homepageLabel(remote) === "GitHub" ? t("github-release") : t("code")}
            </MenuItem>}
            {!remote && <MenuItem onClick={() => open(false)}>{t("folder")}</MenuItem>}
            <MenuItem disabled={local || copy} onClick={() => act(app, "update")}>{t("update")}</MenuItem>
            <MenuItem onClick={() => confirm("uninstall")}>{t("uninstall")}</MenuItem>
            <MenuItem onClick={() => confirm("purge")}>{t("purge")}</MenuItem>
          </MenuList></MenuPopover>
        </Menu>
      </div>
      <Suspense fallback={null}>
        <SoftwareSettings takeover={takeover} setTakeover={setTakeover} id={id} busy={busy}
          revision={revision} running={app.running} notify={notify} restart={() => act(app, "restart")}
          more={<>
            <Profiles id={id} busy={busy} changed={changed} revision={revision} notify={notify}/>
            {!app.tray && app.program && <FoldSwitch id={id} busy={busy} running={app.running}/>}
            <section><h3>{t("info")}</h3>
              <dl>
                {app.description && <><dt>{t("description")}</dt><dd>{app.description}</dd></>}
                {app.version && <><dt>{t("version")}</dt><dd>{app.version}</dd></>}
                <AppApi id={id} busy={busy} revision={revision}/>
                <dt>{t("category")}</dt><dd>
                  <select aria-label={t("category")} disabled={busy || saving} value={app.category ?? ""}
                    onChange={e => update({ category: e.target.value || null })}>
                    <option value="">{t("noCategory")}</option>
                    {app.category && !categories.includes(app.category) && <option disabled>{app.category}</option>}
                    {categories.map(name => <option key={name}>{name}</option>)}
                  </select>
                </dd>
                <dt>{t("tags")}</dt><dd className="metadata">
                  {app.tags.map((name, i) => <button key={i} disabled={busy || saving}
                    aria-label={t("deleteTag") + name}
                    onClick={() => update({ tags: app.tags.filter((_, j) => i !== j) })}>{name} ×</button>)}
                  <input aria-label={t("addTag")} placeholder={t("addTag")} disabled={busy || saving}
                    value={tag} onChange={e => setTag(e.target.value)} onKeyDown={e => {
                      const name = tag.trim();
                      if (e.key === "Enter" && !e.nativeEvent.isComposing && name && !app.tags.includes(name))
                        void update({ tags: [...app.tags, name] });
                    }}/>
                </dd>
              </dl>
            </section>
            <section>
              <div className="activity-heading"><h3>{t("agent")}</h3>
                <button onClick={showActivity}>{t("allActivity")}</button>
              </div>
              <Timeline app={id} apps={[app]} key={revision}/>
            </section>
          </>}
          technical={<>
            <section><h3>{t("location")}</h3>
              <div className="panel setting-row">
                <span className="setting-label">{location?.replace(/^\\\\\?\\(?=[A-Za-z]:)/, "")}</span>
                <button onClick={() => open(!remote)}><Folder16Regular/>{t("open")}</button>
                {(local || copy) && <Migration id={id} busy={busy} running={app.running} revision={revision}
                  changed={changed} notify={notify}/>}
              </div>
            </section>
            <dl>
              <dt>{t("source")}</dt><dd>{local ? t("localInfo") : copy ? t("copyInfo") : sourceLabel(app.source)}</dd>
              <dt>{t("entry")}</dt><dd title={app.cwd}>{[app.program, ...app.args].join(" ")}</dd>
            </dl>
            <section><h3>{t("logs")}</h3><Logs text={app.logs.join("\n")}/></section>
          </>}/>
      </Suspense>
      {remove && <dialog ref={el => { if (el && !el.open) el.showModal(); }} onCancel={() => confirm(undefined)}>
        <h2>{t("confirm")}{t(remove)}「{app.name}」？</h2>
        <p>{t(local ? "original" : remove === "purge" ? "remove" : "keep")}</p>
        <footer>
          <button onClick={() => confirm(undefined)}>{t("cancel")}</button>
          <button className="danger" disabled={busy} onClick={() => {
            act(app, remove);
            confirm(undefined);
          }}>{t(remove)}</button>
        </footer>
      </dialog>}
    </>}
  </aside>;
}
