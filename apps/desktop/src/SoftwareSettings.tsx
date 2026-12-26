import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { ChevronDown16Regular, ChevronRight16Regular } from "@fluentui/react-icons";
import { Dropdown, Input, Option, SpinButton, Spinner, Switch } from "@fluentui/react-components";
import { invoke } from "@tauri-apps/api/core";
import { ConfigDialog, type ConfigTarget } from "./ConfigDialog";
import { runState } from "./runState";
import { t } from "./i18n";
import {
  takeoverMessage, type Takeover, displayValue, parseValue, shouldRestart, toggleState,
  groupSettings, groupSummary, isExpanded, type Expansion,
  type AppSettings, type Item, type Setting, type SetOutcome, type Toggle, type Value,
} from "./model/settings";

function Label({ item }: { item: Item }) {
  return <div className="setting-label">{item.label}
    {item.help && <div className="setting-help">{item.help}</div>}
  </div>;
}

function SettingRow({ setting, disabled, save }: {
  setting: Setting; disabled: boolean; save: (value: Value) => void;
}) {
  const { kind, value, options, label } = setting;
  const display = displayValue(kind, value, options);
  const [invalid, setInvalid] = useState(false);

  function commit(input: string | boolean) {
    const next = parseValue(kind, input, options, setting);
    setInvalid(next === undefined);
    if (next !== undefined && next !== value) save(next);
  }

  function control() {
    const props = { "aria-label": label, disabled };
    switch (kind) {
      case "bool":
        return <Switch {...props} checked={display === true} onChange={(_, data) => commit(data.checked)}/>;
      case "number":
        return <SpinButton {...props} className="setting-input" precision={10}
          min={setting.min ?? undefined} max={setting.max ?? undefined}
          value={typeof value === "number" ? value : null} displayValue={String(display)}
          onChange={(_, data) => commit(data.displayValue ?? String(data.value))}/>;
      case "select": {
        const index = options.findIndex(option => option.value === value);
        return <Dropdown {...props} className="setting-input" value={String(display)}
          selectedOptions={index < 0 ? [] : [String(index)]}
          onOptionSelect={(_, data) => { if (data.optionValue !== undefined) commit(data.optionValue); }}>
          {options.map((option, i) => <Option key={i} value={String(i)}>{option.label}</Option>)}
        </Dropdown>;
      }
      case "text":
        return <Input {...props} className="setting-input" key={String(display)}
          defaultValue={String(display)} onBlur={e => {
            if (e.target.value !== display) commit(e.target.value);
          }} onKeyDown={e => {
            if (e.key === "Enter" && !e.nativeEvent.isComposing) e.currentTarget.blur();
          }}/>;
    }
  }

  return <div className="setting-row">
    <Label item={setting}/>
    {value === null && <span className="setting-help">{t("unset")}</span>}
    {control()}
    {invalid && <div role="alert">{t("invalidNumber")}</div>}
  </div>;
}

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
  const [view, setView] = useState<AppSettings>();
  const [error, setError] = useState("");
  const [version, setVersion] = useState(0);
  const [writing, setWriting] = useState(false);
  const [writeError, setWriteError] = useState("");
  const [target, open] = useState<ConfigTarget>();
  const [ask, setAsk] = useState(false);
  const [refreshing, setRefreshing] = useState(false);
  const disabled = busy || writing || refreshing || !!error;
  function refresh() {
    setRefreshing(true);
    setVersion(n => n + 1);
  }

  useEffect(() => {
    if (writing) return;
    let active = true;
    invoke<AppSettings>("app_settings", { id }).then(result => {
      if (active) { setView(result); setError(""); }
    }).catch(e => { if (active) setError(String(e)); })
      .finally(() => { if (active) setRefreshing(false); });
    return () => { active = false; };
  }, [id, revision, running, version, writing]);

  function saved(result: SetOutcome) {
    setWriteError("");
    open(undefined);
    setAsk(shouldRestart(result));
    refresh();
  }

  async function authorize(key: string) {
    setWriting(true);
    setWriteError("");
    try {
      await runState("takeover", id, { key });
      setTakeover();
      refresh();
    } catch (e) {
      setWriteError(String(e));
    } finally {
      setWriting(false);
    }
  }

  async function change(item: Setting | Toggle, value: Value) {
    setWriting(true);
    setWriteError("");
    try {
      if ("state" in item) {
        const next = await runState<Toggle>("set_toggle", id, { key: item.id, on: value });
        if (takeover?.id === id && takeover.key === item.id) setTakeover();
        setView(current => current && { ...current,
          toggles: current.toggles.map(toggle => toggle.id === next.id ? next : toggle),
        });
        refresh();
      } else {
        saved(await runState<SetOutcome>("set_setting", id, { key: item.id, value }));
      }
    } catch (e) {
      const hint = takeoverMessage(e);
      if (hint && "state" in item) {
        setTakeover({ id, key: item.id, message: hint });
        return;
      }
      const message = item.label + " · " + String(e);
      setWriteError(message);
      notify(message);
      // 组合开关可能已有部分操作成功。
      refresh();
    } finally {
      setWriting(false);
    }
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
        {card.toggles.map(toggle => {
          const { checked, mixed } = toggleState(toggle.state);
          return <div className="setting-row" key={toggle.id}>
            <Label item={toggle}/>
            {mixed && <span className="mixed-label">{t("mixed")}</span>}
            <Switch aria-label={toggle.label} checked={checked} disabled={disabled}
              input={mixed ? { role: "checkbox", "aria-checked": "mixed" } : {}}
              indicator={{ className: mixed ? "mixed-indicator" : "" }}
              onChange={(_, data) => change(toggle, data.checked)}/>
            {takeover?.id === id && takeover.key === toggle.id && <div role="alert">
              <p>{takeover.message}</p>
              <button disabled={disabled} onClick={() => authorize(toggle.id)}>{t("takeover")}</button>
            </div>}
            {toggle.parts.map((part, i) => part.error && <div key={i} role="alert">{part.error}</div>)}
          </div>;
        })}
        {card.settings.map(setting => <SettingRow key={setting.id} setting={setting}
          disabled={disabled || !!setting.configError} save={value => change(setting, value)}/>)}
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
