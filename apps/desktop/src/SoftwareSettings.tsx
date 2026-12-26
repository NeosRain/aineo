import { useContext, useEffect, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { ChevronDown16Regular, ChevronRight16Regular } from "@fluentui/react-icons";
import { Spinner } from "@fluentui/react-components";
import { invoke } from "@tauri-apps/api/core";
import { ConfigDialog, type ConfigTarget } from "./ConfigDialog";
import { SettingsRow, SettingsSync, useEditor } from "./SettingsRows";
import { t } from "./i18n";
import {
  type Takeover, shouldRestart,
  groupSettings, groupSummary, isExpanded, type Expansion,
  type AppSettings, type Item, type SetOutcome, type Toggle,
} from "./model/settings";

type ActionResult = { code: number; timed_out: boolean; stdout: string; stderr: string };
type Notify = (message: string) => void;

function Actions({ id, items, disabled, notify, refresh }: {
  id: string; items: Item[]; disabled: boolean; notify: Notify; refresh: () => void;
}) {
  const [results, setResults] = useState<Record<string, ActionResult | "pending" | undefined>>({});
  async function run(item: Item) {
    const key = item.id;
    setResults(old => ({ ...old, [key]: "pending" }));
    try {
      const output = await invoke<ActionResult>("run_action", { id, key });
      setResults(old => ({ ...old, [key]: output }));
      notify([item.label, output.timed_out && t("timedOut"), t("exitCode") + " " + output.code]
        .filter(Boolean).join(" · "));
    } catch (e) {
      setResults(old => ({ ...old, [key]: undefined }));
      notify(String(e));
    } finally {
      refresh();
    }
  }

  if (!items.length) return null;
  return <div className="actions">
    {items.map(item => {
      const pending = results[item.id] === "pending";
      return <button key={item.id} disabled={pending || disabled} onClick={() => run(item)}
        title={item.help ?? undefined} aria-description={item.help ?? undefined}>
        {pending && <Spinner size="tiny"/>}{item.label}
      </button>;
    })}
    {items.map(item => {
      const result = results[item.id];
      if (!result || result === "pending" || !(result.stdout || result.stderr)) return null;
      return <details key={item.id}>
        <summary>{item.label} · {t("output")} · {t("exitCode")} {result.code}</summary>
        {result.stdout && <><div>{t("stdout")}</div><pre>{result.stdout}</pre></>}
        {result.stderr && <><div>{t("stderr")}</div><pre>{result.stderr}</pre></>}
      </details>;
    })}
  </div>;
}

function useExpansion(id: string) {
  const storageKey = "aineo.detail." + id;
  const [saved, setSaved] = useState<Expansion>(() => {
    try {
      const value = JSON.parse(localStorage.getItem(storageKey) ?? "{}");
      if (value && typeof value === "object" && !Array.isArray(value)) return value;
    } catch (e) {
      console.warn(t("readCardsFailed"), e);
    }
    return {};
  });
  function remember(key: string, expanded: boolean) {
    const next = { ...saved, [key]: expanded };
    setSaved(next);
    try {
      localStorage.setItem(storageKey, JSON.stringify(next));
    } catch (e) {
      console.warn(t("saveCardsFailed"), e);
    }
  }
  return { saved, remember };
}

function Card({ name, title, summary, keys, saved, remember, children }: {
  name: string; title: string; summary: string; keys: string[]; children: ReactNode;
} & ReturnType<typeof useExpansion>) {
  const body = useRef<HTMLDivElement>(null);
  const [alert, setAlert] = useState(false);
  // 子组件可能异步报错或收到托盘的接管提示。保持挂载，临时展开不覆盖用户选择。
  useLayoutEffect(() => {
    const node = body.current!;
    const check = () => setAlert(!!node.querySelector('[role="alert"]'));
    check();
    const observer = new MutationObserver(check);
    observer.observe(node, { childList: true, subtree: true });
    return () => observer.disconnect();
  }, []);
  const expanded = isExpanded(name, keys, saved, alert);
  return <section className="detail-card">
    <button className="card-title" aria-expanded={expanded} aria-disabled={alert}
      onClick={() => { if (!alert) remember(name, !expanded); }}>
      {expanded ? <ChevronDown16Regular/> : <ChevronRight16Regular/>}
      <span>{title}</span>
      {!expanded && <small>{summary}</small>}
    </button>
    <div ref={body} hidden={!expanded}>{children}</div>
  </section>;
}

export default function SoftwareSettings({
  takeover, setTakeover, id, revision, running, busy, notify, restart, more, technical,
}: {
  more: ReactNode; technical: ReactNode;
  takeover?: Takeover; setTakeover: (value?: Takeover) => void;
  id: string; revision: number; running: boolean; busy: boolean; notify: Notify; restart: () => void;
}) {
  const expansion = useExpansion(id);
  const sync = useContext(SettingsSync);
  const cached = sync?.reads.get(id);
  const [view, setView] = useState<AppSettings>();
  const [error, setError] = useState("");
  const [version, setVersion] = useState(0);
  const editor = useEditor({ id, takeover, setTakeover, notify, saved, refresh });
  const { writing, writeError, setWriteError } = editor;
  const [target, open] = useState<ConfigTarget>();
  const [ask, setAsk] = useState(false);
  const [refreshing, setRefreshing] = useState(false);
  const disabled = busy || writing || refreshing || !!cached?.refreshing || !!error;
  function refresh(next?: Toggle) {
    sync?.refresh(id);
    if (next) setView(current => current && { ...current,
      toggles: current.toggles.map(toggle => toggle.id === next.id ? next : toggle),
    });
    setRefreshing(true);
    setVersion(n => n + 1);
  }

  useEffect(() => {
    if (writing || cached?.refreshing) return;
    // 搜索期间详情复用同一次读取，继续输入或打开详情不再请求全部设置。
    if (cached?.result !== undefined) {
      if (typeof cached.result === "string") setError(cached.result);
      else { setView(cached.result); setError(""); }
      setRefreshing(false);
      return;
    }
    let active = true;
    invoke<AppSettings>("app_settings", { id }).then(result => {
      if (active) { setView(result); setError(""); }
    }).catch(e => { if (active) setError(String(e)); })
      .finally(() => { if (active) setRefreshing(false); });
    return () => { active = false; };
  }, [id, revision, running, version, writing, cached]);

  function saved(result: SetOutcome) {
    setWriteError("");
    open(undefined);
    setAsk(shouldRestart(result));
    refresh();
  }

  if (!view && !error) return null;
  const { actions, cards } = groupSettings(view ?? { configs: [], toggles: [], actions: [] });
  const keys = cards.map(card => card.group === null ? "settings" : "group:" + card.group);
  const actionProps = { id, disabled, notify, refresh };
  const cardProps = { ...expansion, keys };
  return <>
    {error && <p role="alert">{error}</p>}
    {writeError && <p role="alert">{writeError}</p>}
    <Actions {...actionProps} items={actions}/>
    {cards.map((card, index) =>
      <Card {...cardProps} key={keys[index]} name={keys[index]}
        title={card.group ?? t("settings")} summary={groupSummary(card)}>
        {card.errors.map(message => <p key={message} role="alert">{message}</p>)}
        {card.toggles.map(item => <SettingsRow key={item.id} item={item} editor={editor} disabled={disabled}/>)}
        {card.settings.map(item => <SettingsRow key={item.id} item={item} editor={editor} disabled={disabled}/>)}
        <Actions {...actionProps} items={card.actions}/>
      </Card>)}
    <Card {...cardProps} name="more" title={t("more")} summary={t("moreHint")}>
      <div className="card-sections">{more}</div>
    </Card>
    <Card {...cardProps} name="technical" title={t("technical")} summary={t("technicalHint")}>
      <div className="card-sections">
        {!!view?.configs.length && <section><h3>{t("configs")}</h3>
          <div className="panel">
            {view.configs.map(config => <div className="setting-row" key={config.id}>
              <div className="setting-label">{config.path}
                <div className="setting-help">{t(config.exists ? "exists" : "missing")}</div>
              </div>
              <button disabled={disabled} onClick={() => open({ config, mode: "editRaw" })}>{t("editRaw")}</button>
              <button disabled={disabled} onClick={() => open({ config, mode: "backups" })}>{t("backups")}</button>
              {config.error && <div role="alert">{config.error}</div>}
            </div>)}
          </div>
        </section>}
        {technical}
      </div>
    </Card>
    {target && <ConfigDialog id={id} target={target} close={() => open(undefined)} saved={saved}/>}
    {ask && <dialog ref={el => { if (el && !el.open) el.showModal(); }} onCancel={() => setAsk(false)}>
      <h2>{t("restartPrompt")}</h2>
      <footer>
        <button onClick={() => setAsk(false)}>{t("later")}</button>
        <button className="primary" disabled={busy} onClick={() => { setAsk(false); restart(); }}>
          {t("now")}
        </button>
      </footer>
    </dialog>}
  </>;
}
