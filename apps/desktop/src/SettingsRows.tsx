import { createContext, useContext, useState } from "react";
import { Dropdown, Input, Option, SpinButton, Switch } from "@fluentui/react-components";
import { highlight, type Editable, type Reads } from "./model/search";
import { runState } from "./runState";
import { t } from "./i18n";
import {
  takeoverMessage, displayValue, parseValue, toggleState, type Takeover, type Item,
  type Setting, type SetOutcome, type Toggle, type Value,
} from "./model/settings";

// 切换详情和结果时，同一软件仍共用写入锁和搜索数据。
export const SettingsSync = createContext<{
  reads: Reads;
  writing: Set<string>;
  setWriting: (id: string, writing: boolean) => void;
  refresh: (id: string) => void;
  requireRestart: (id: string) => void;
} | null>(null);

export type EditorProps = {
  id: string; takeover?: Takeover; setTakeover: (value?: Takeover) => void;
  notify: (message: string) => void;
};

export function useEditor({ id, takeover, setTakeover, notify, saved, refresh }: EditorProps & {
  saved: (result: SetOutcome) => void; refresh: (toggle?: Toggle) => void;
}) {
  const sync = useContext(SettingsSync);
  const writing = sync?.writing.has(id) ?? false;
  const setWriting = (value: boolean) => sync?.setWriting(id, value);
  const [writeError, setWriteError] = useState("");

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
        refresh(next);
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

  return { id, takeover, writing, writeError, setWriteError, change, authorize };
}

function Label({ item, terms }: { item: Item; terms?: string[] }) {
  function marked(text: string) {
    return terms ? highlight(text, terms).map(({ text, hit }, i) =>
      hit ? <mark key={i}>{text}</mark> : text) : text;
  }
  const group = terms && item.group;
  return <div className="setting-label">{marked(item.label)}
    {(group || item.help) && <div className="setting-help">
      {group}{group && item.help && " · "}{item.help && marked(item.help)}
    </div>}
  </div>;
}

function SettingRow({ setting, disabled, save, terms }: {
  terms?: string[];
  setting: Exclude<Editable, Toggle>; disabled: boolean; save: (value: Value) => void;
}) {
  const { kind, value, options, label } = setting;
  const display = displayValue(kind, value, options);
  const [invalid, setInvalid] = useState(false);

  function commit(input: string | boolean) {
    const next = parseValue(kind, input, options, setting);
    setInvalid(next === undefined);
    const same = Array.isArray(next) && Array.isArray(value)
      ? next.length === value.length && next.every((item, i) => item === value[i])
      : next === value;
    if (next !== undefined && !same) save(next);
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
      case "hotkey":
        return <Input {...props} className="setting-input" key={String(display)}
          defaultValue={String(display)} onBlur={e => {
            if (e.target.value !== display) commit(e.target.value);
          }} onKeyDown={e => {
            if (e.key === "Enter" && !e.nativeEvent.isComposing) e.currentTarget.blur();
          }}/>;
    }
  }

  return <div className="setting-row">
    <Label item={setting} terms={terms}/>
    {setting.is_default && <span className="setting-default">{t("settingDefault")}</span>}
    {value === null && <span className="setting-help">{t("unset")}</span>}
    {control()}
    {terms && setting.configError && <div role="alert">{setting.configError}</div>}
    {invalid && <div role="alert">{t("invalidNumber")}</div>}
  </div>;
}

export function SettingsRow({ item, editor, disabled, terms }: {
  terms?: string[];
  item: Editable; editor: ReturnType<typeof useEditor>; disabled: boolean;
}) {
  const { id, takeover, change, authorize } = editor;
  if (!("state" in item)) return <SettingRow setting={item} terms={terms}
    disabled={disabled || !!item.configError} save={value => change(item, value)}/>;
  const toggle = item;
  const { checked, mixed } = toggleState(toggle.state);
  return <div className="setting-row">
    <Label item={toggle} terms={terms}/>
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
}
