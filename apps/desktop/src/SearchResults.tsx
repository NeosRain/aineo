import { useContext, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Icon, type Action } from "./Detail";
import { SettingsRow, SettingsSync, useEditor, type EditorProps } from "./SettingsRows";
import { t } from "./i18n";
import type { AppView } from "./model/apps";
import { shouldRestart, type AppSettings } from "./model/settings";
import {
  finishRead, planReads, refreshRead, restartPending, stoppedApps, type Read, type Reads, type searchLibrary,
} from "./model/search";

export function useSearchSettings(apps: AppView[], enabled: boolean, revision: number) {
  const [reads, setReads] = useState<Reads>(new Map());
  // 多个并行读取陆续完成时，只启动新增的请求。
  const started = useRef(new WeakSet<Read>());
  const [pending, setPending] = useState(new Set<string>());
  const [writing, updateWriting] = useState(new Set<string>());
  const before = useRef(apps);
  // 渲染时就更新读取计划，首次输入不会先显示软件详情。
  const plan = planReads(reads, enabled ? apps : [], revision);
  if (plan !== reads) setReads(plan);

  useEffect(() => {
    for (const [id, request] of plan) {
      if (started.current.has(request) || (request.result !== undefined && !request.refreshing && !request.stale)) continue;
      started.current.add(request);
      const finish = (value: AppSettings | string) => setReads(old => finishRead(old, id, request, value));
      invoke<AppSettings>("app_settings", { id }).then(finish, error => finish(String(error)));
    }
  }, [plan]);

  useEffect(() => {
    for (const id of stoppedApps(before.current, apps)) {
      setPending(old => restartPending(old, id, "stopped"));
    }
    before.current = apps;
  }, [apps]);

  const data = new Map<string, AppSettings | string>();
  for (const [id, read] of plan) {
    if (read.result !== undefined) data.set(id, read.result);
  }
  function refresh(id: string) {
    setReads(old => refreshRead(old, id));
  }
  function setWriting(id: string, value: boolean) {
    updateWriting(old => {
      const next = new Set(old);
      if (value) next.add(id);
      else next.delete(id);
      return next;
    });
  }
  function requireRestart(id: string) {
    setPending(old => restartPending(old, id, "required"));
  }
  function restarted(id: string, success: boolean) {
    setPending(old => restartPending(old, id, success ? "restarted" : "failed"));
  }
  return { data, pending, restarted, sync: { reads: plan, writing, setWriting, refresh, requireRestart } };
}

type View = ReturnType<typeof searchLibrary>;
type Props = Omit<EditorProps, "id"> & {
  view: View; open: (id: string) => void; busy: Record<string, Parameters<Action>[1]>;
  restart: (app: AppView) => Promise<boolean>; pending: Set<string>;
};

function ResultGroup({ app, items, view, open, busy, restart, pending, ...props }: Props & {
  app: AppView; items: View["matches"][number]["items"];
}) {
  const { id } = app;
  const sync = useContext(SettingsSync);
  const refresh = () => sync?.refresh(id);
  const editor = useEditor({ ...props, id, refresh, saved(result) {
    if (shouldRestart(result)) sync?.requireRestart(id);
    refresh();
  } });
  const disabled = editor.writing || id in busy || !!sync?.reads.get(id)?.refreshing;
  return <section>
    <div className="result-title">
      <Icon app={app}/><strong>{app.name}</strong>
      {pending.has(id) && <span>{t("restartNeeded")}</span>}
      {pending.has(id) && app.running &&
        <button disabled={disabled} onClick={() => restart(app)}>{t("restart")}</button>}
      <button className="open-detail" onClick={() => open(id)}>{t("openDetail")}</button>
    </div>
    {editor.writeError && <p role="alert">{editor.writeError}</p>}
    <div className="panel">
      {items.map(item => <SettingsRow key={("state" in item ? "toggle:" : "setting:") + item.id}
        item={item} editor={editor} disabled={disabled} terms={view.terms}/>)}
    </div>
  </section>;
}

export function SearchResults(props: Props) {
  const { view, open } = props;
  return <aside className="detail search-results">
    {view.kind === "empty" && <p>{t("noSearchResults")}</p>}
    {view.matches.map(({ app, items }) =>
      <ResultGroup key={app.id} {...props} app={app} items={items}/>)}
    {view.kind !== "matches" && view.errors.map(({ app, message }) => <section key={app.id}>
      <div className="result-title">
        <Icon app={app}/><strong>{app.name}</strong>
        <button className="open-detail" onClick={() => open(app.id)}>{t("openDetail")}</button>
      </div>
      <p role="alert">{message}</p>
    </section>)}
  </aside>;
}
