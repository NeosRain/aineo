import { Fragment, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Bot16Regular, Person16Regular } from "@fluentui/react-icons";
import { t } from "./i18n";
import { actionName, dayLabel } from "./model/activity";
import type { AppView } from "./model/apps";

type Entry = {
  time: number; actor: string; app: string | null; action: string;
  ok: boolean; error: string | null;
};
type Page = { records: Entry[]; next: [number, number] | null };
type Links = { apps: AppView[]; open: (id: string) => void };

export function ActivityPage({ initialApp, apps, open }: Links & { initialApp: string }) {
  const [app, setApp] = useState(initialApp);
  const [source, setSource] = useState("all");
  const [failed, setFailed] = useState(false);
  return <div className="activity">
    <h1>{t("agent")}</h1>
    <div className="activity-filters">
      <label>{t("source")}
        <select value={source} onChange={e => setSource(e.target.value)}>
          <option value="all">{t("allSources")}</option>
          <option value="agent">Agent</option>
          <option value="me">{t("myself")}</option>
        </select>
      </label>
      <select aria-label={t("allApps")} value={app} onChange={e => setApp(e.target.value)}>
        <option value="">{t("allApps")}</option>
        {apps.map(item => <option key={item.id} value={item.id}>{item.name}</option>)}
      </select>
      <label><input type="checkbox" checked={failed} onChange={e => setFailed(e.target.checked)}/>
        {t("failedOnly")}</label>
    </div>
    <Timeline key={JSON.stringify([app, source, failed])} apps={apps} open={open}
      app={app} source={source} failed={failed}/>
  </div>;
}

type Props = { apps: AppView[]; app: string; source?: string; failed?: boolean; open?: Links["open"] };

export function Timeline({ apps, app, source = "all", failed = false, open }: Props) {
  const [page, setPage] = useState<Page>();
  const [error, setError] = useState("");
  const [loading, setLoading] = useState(false);
  const more = useRef<() => void>(() => {});
  const full = !!open;

  useEffect(() => {
    const size = full ? 50 : 5;
    let active = true;
    let pending = false;
    let current: Page | undefined;
    let firstNext: Page["next"] = null;
    async function read(append = false) {
      if (pending || document.hidden) return;
      pending = true;
      if (append) setLoading(true);
      try {
        const filter = { app: app || null, source, failed_only: failed, limit: size,
          before: append ? current?.next : null };
        const result = await invoke<Page>("activity_page", { filter });
        if (!active) return;
        if (append && current) {
          current = { records: current.records.concat(result.records), next: result.next };
        } else {
          // 首屏边界移动时重读已展开的范围，避免跨页重复或遗漏。
          if (current && current.records.length > size) {
            if (result.next && firstNext && result.next[0] === firstNext[0] && result.next[1] === firstNext[1]) {
              current = { ...current, records: result.records.concat(current.records.slice(size)) };
            } else {
              current = await invoke<Page>("activity_page", { filter: { ...filter, limit: current.records.length } });
              if (!active) return;
            }
          } else {
            current = result;
          }
          firstNext = result.next;
        }
        setPage(current);
        setError("");
      } catch (e) {
        if (active) setError(String(e));
      } finally {
        pending = false;
        if (active) setLoading(false);
      }
    }
    more.current = () => read(true);
    const refresh = () => read();
    refresh();
    const timer = window.setInterval(refresh, 5000);
    document.addEventListener("visibilitychange", refresh);
    return () => {
      active = false;
      clearInterval(timer);
      document.removeEventListener("visibilitychange", refresh);
    };
  }, [app, source, failed, full]);

  const names = new Map(apps.map(item => [item.id, item.name]));
  const now = new Date();
  return <div className="timeline">
    {error && <p role="alert">{error}</p>}
    {!error && !page?.records.length && <p>{t(page ? "noActivity" : "loading")}</p>}
    {page?.records.map((row, index, rows) => {
      const day = dayLabel(row.time, now);
      const me = ["界面", "托盘", "命令行", "aineo"].includes(row.actor);
      const id = row.app;
      const name = id && names.get(id);
      return <Fragment key={index}>
        {(!index || day !== dayLabel(rows[index - 1].time, now)) && <h3>{day}</h3>}
        <div className="activity-row" data-failed={!row.ok}>
          <time>{new Date(row.time * 1000).toLocaleTimeString("zh-CN", { hour12: false })}</time>
          <span className="actor">{me ? <Person16Regular/> : <Bot16Regular/>}
            {row.actor.replace(/^mcp:/, "")}</span>
          <span>{actionName(row.action)}</span>
          {open && id && name ? <button onClick={() => open(id)}>{name}</button>
            : <span>{name || id || "—"}</span>}
          <strong>{t(row.ok ? "done" : "failed")}</strong>
          {!row.ok && <div className="activity-error">{row.error || t("noReason")}</div>}
        </div>
      </Fragment>;
    })}
    {full && page?.next && <button disabled={loading} onClick={() => more.current()}>
      {t(loading ? "loading" : "moreActivity")}</button>}
  </div>;
}
