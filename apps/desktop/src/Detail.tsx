import { runState } from "./runState";
import { lazy, Suspense, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Menu, MenuTrigger, MenuPopover, MenuList, MenuItem } from "@fluentui/react-components";
import {
  Code16Regular, Dismiss20Regular, Folder16Regular, MoreHorizontal20Regular,
  Play16Regular, Stop16Regular,
} from "@fluentui/react-icons";
import { iconButtonProps, iconColor, sourceLabel, statusLabel, type AppView } from "./model/apps";
import { t } from "./i18n";
import { Migration } from "./Migration";

const SoftwareSettings = lazy(() => import("./SoftwareSettings"));

type Removal = "uninstall" | "purge";
export type Action = (app: AppView, action: "launch" | "stop" | "restart" | "update" | Removal) => void;
type AppDetail = AppView & {
  dir: string; program: string; args: string[]; cwd: string; logs: string[];
  source_location: { Url: string } | { Folder: string };
};

export function Icon({ app }: { app: AppView }) {
  return <span aria-hidden className="icon" style={{ backgroundColor: iconColor(app.id) }}>
    {Array.from(app.name || app.id)[0]}
  </span>;
}

export function Status({ app }: { app: AppView }) {
  return <span className={app.running ? "running" : ""}>{statusLabel(app)}</span>;
}

export function RunButton({ app, act, busy, full }: {
  app: AppView; act: Action; busy: boolean; full?: boolean;
}) {
  const action = app.running ? "stop" : "launch";
  return <button className={full ? "primary" : "run"} {...iconButtonProps(action)} disabled={busy}
    onClick={() => act(app, action)}>
    {app.running ? <Stop16Regular/> : <Play16Regular/>}{full && t(action)}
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

export function Detail({ id, close, busy, act, running, revision, notify, changed }: {
  changed: () => void;
  id: string; close: () => void; busy: boolean; act: Action;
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

  const local = app?.source === "local";
  const copy = app?.source === "copy";
  const location = app && "Folder" in app.source_location ? app.source_location.Folder : app?.dir;
  return <aside>
    <button className="close" {...iconButtonProps("close")} onClick={close}><Dismiss20Regular/></button>
    {error && <p role="alert">{error}</p>}
    {!app ? !error && t("loading") : <>
      <div className="identity">
        <Icon app={app}/><div><h2>{app.name}</h2>
          {app.description && app.description + " · "}<Status app={app}/>
        </div>
      </div>
      <div className="actions">
        <RunButton full app={app} act={act} busy={busy}/>
        <button onClick={() => open(false)}><Folder16Regular/>{t("folder")}</button>
        <button onClick={() => open(true)}><Code16Regular/>{t("code")}</button>
        <Menu>
          <MenuTrigger disableButtonEnhancement>
            <button {...iconButtonProps("more")} disabled={busy}><MoreHorizontal20Regular/></button>
          </MenuTrigger>
          <MenuPopover><MenuList>
            <MenuItem disabled={local || copy} onClick={() => act(app, "update")}>{t("update")}</MenuItem>
            <MenuItem onClick={() => confirm("uninstall")}>{t("uninstall")}</MenuItem>
            <MenuItem onClick={() => confirm("purge")}>{t("purge")}</MenuItem>
          </MenuList></MenuPopover>
        </Menu>
      </div>
      <dl>
        <dt>{t("source")}</dt><dd>{local ? t("localInfo") : copy ? t("copyInfo") : sourceLabel(app.source)}</dd>
        <dt>{t("location")}</dt><dd>{location?.replace(/^\\\\\?\\(?=[A-Za-z]:)/, "")}
        {(local || copy) && <Migration id={id} busy={busy} running={app.running} revision={revision}
          changed={changed} notify={notify}/>}</dd>
        <dt>{t("entry")}</dt><dd title={app.cwd}>{[app.program, ...app.args].join(" ")}</dd>
        <dt>{t("tags")}</dt><dd>{app.tags.join(" · ") || t("uncategorized")}</dd>
      </dl>
      <Suspense fallback={null}>
        <SoftwareSettings id={id} busy={busy} revision={revision} running={app.running}
          notify={notify} restart={() => act(app, "restart")}/>
      </Suspense>
      <section><h3>{t("logs")}</h3><Logs text={app.logs.join("\n")}/></section>
      <section><h3>{t("agent")}</h3>{t("soon")}</section>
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
