import { useEffect, useState } from "react";
import { Dropdown, Input, Option, SpinButton, Spinner, Switch } from "@fluentui/react-components";
import { invoke } from "@tauri-apps/api/core";
import { ConfigDialog, type ConfigTarget } from "./ConfigDialog";
import { runState } from "./runState";
import { t } from "./i18n";
import {
  takeoverMessage, type Takeover, displayValue, parseValue, sections, shouldRestart, toggleState,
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

function ActionRow({ id, item, disabled, notify, refresh }: {
  id: string; item: Item; disabled: boolean; notify: Notify; refresh: () => void;
}) {
  const [pending, setPending] = useState(false);
  const [result, setResult] = useState<ActionResult>();
  async function run() {
    setPending(true);
    setResult(undefined);
    try {
      const output = await invoke<ActionResult>("run_action", { id, key: item.id });
      setResult(output);
      notify([item.label, output.timed_out && t("timedOut"), t("exitCode") + " " + output.code]
        .filter(Boolean).join(" · "));
    } catch (e) {
      notify(String(e));
    } finally {
      setPending(false);
      refresh();
    }
  }

  return <div className="setting-row">
    <button disabled={pending || disabled} onClick={run}>
      {pending && <Spinner size="tiny"/>}{item.label}
    </button>
    {item.help && <span className="setting-help">{item.help}</span>}
    {result && (result.stdout || result.stderr) && <details>
      <summary>{t("output")} · {t("exitCode")} {result.code}</summary>
      {result.stdout && <><div>{t("stdout")}</div><pre>{result.stdout}</pre></>}
      {result.stderr && <><div>{t("stderr")}</div><pre>{result.stderr}</pre></>}
    </details>}
  </div>;
}

export default function SoftwareSettings({ takeover, setTakeover, id, revision, running, busy, notify, restart }: {
  takeover?: Takeover; setTakeover: (value?: Takeover) => void;
  id: string; revision: number; running: boolean; busy: boolean; notify: Notify; restart: () => void;
}) {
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

  if (!view) return error ? <p role="alert">{error}</p> : null;
  const shown = sections(view);
  return <>
    {error && <p role="alert">{error}</p>}
    {writeError && <p role="alert">{writeError}</p>}
    {shown.includes("toggles") && <section><h3>{t("toggles")}</h3>
      <div className="panel">
        {view.toggles.map(toggle => {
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
      </div>
    </section>}
    {shown.includes("settings") && <section><h3>{t("settings")}</h3>
      <div className="panel">
        {view.configs.filter(config => config.settings.length).map(config =>
          <div key={config.id}>
            <div className="setting-help">{config.path}</div>
            {config.settings.map(setting => <SettingRow key={setting.id} setting={setting}
              disabled={disabled || !!config.error} save={value => change(setting, value)}/>)}
          </div>)}
      </div>
    </section>}
    {shown.includes("actions") && <section><h3>{t("actions")}</h3>
      <div className="panel">
        {view.actions.map(item => <ActionRow key={item.id} id={id} item={item}
          disabled={disabled} notify={notify} refresh={refresh}/>)}
      </div>
    </section>}
    {shown.includes("configs") && <section><h3>{t("configs")}</h3>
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
