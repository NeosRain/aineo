//! 读取软件自己的配置。所有写入共用锁、备份和原子替换。
mod document;
mod yaml;
use crate::{
    activity,
    backup::{self, Backup},
    home::Home,
    launch,
    manifest::{Apply, Choice, ConfigFile, HotkeyFormat, Kind, Setting},
    prefs,
    registry::{self, App, Result, checked_child, invalid, io_error},
    toggle::{self, Host, SystemHost, ToggleView},
};
use document::Document;
use serde::Serialize;
use serde_json::Value;
use std::{
    fs,
    path::{Component, Path, PathBuf},
};

#[derive(Debug, Serialize)]
pub struct AppSettings {
    pub configs: Vec<ConfigView>,
    pub toggles: Vec<ToggleView>,
    pub actions: Vec<ActionView>,
}
#[derive(Debug, Serialize)]
pub struct ConfigView {
    pub id: String,
    pub path: PathBuf,
    pub format: String,
    pub exists: bool,
    pub settings: Vec<SettingView>,
    pub error: Option<String>,
}
#[derive(Debug, Serialize)]
pub struct SettingView {
    /// 清单里的声明顺序，供详情页跨配置文件分组。
    pub order: usize,
    pub group: Option<String>,
    pub id: String,
    pub label: String,
    pub help: Option<String>,
    pub kind: Kind,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub options: Vec<Choice>,
    pub apply: Apply,
    pub value: Value,
    pub is_default: bool,
}
#[derive(Debug, Serialize)]
pub struct ActionView {
    pub group: Option<String>,
    pub id: String,
    pub label: String,
    pub help: Option<String>,
}
#[derive(Debug, Serialize)]
pub struct SetOutcome {
    pub needs_restart: bool,
    pub backup: Option<Backup>,
}

pub(crate) fn expand(dir: &Path, source: &str) -> Result<String> {
    let mut s = source
        .replace("{app}", &dir.join("app").to_string_lossy())
        .replace("{dir}", &dir.to_string_lossy());
    for var in ["APPDATA", "LOCALAPPDATA", "USERPROFILE", "PROGRAMDATA"] {
        let token = format!("%{var}%");
        if s.contains(&token) {
            s = s.replace(
                &token,
                &std::env::var(var).map_err(|e| invalid(dir, format!("无法展开 {token}：{e}")))?,
            );
        }
    }
    Ok(s)
}
pub(crate) fn config_path(app: &App, c: &ConfigFile) -> Result<PathBuf> {
    let raw = expand(&app.dir, &c.path)?.replace('/', std::path::MAIN_SEPARATOR_STR);
    let p = Path::new(&raw);
    if (!p.is_absolute()
        && (p.has_root() || matches!(p.components().next(), Some(Component::Prefix(_)))))
        || p.components().any(|s| s == Component::ParentDir)
    {
        return Err(invalid(p, "配置路径不能越界"));
    }
    let path = app.dir.join(p);
    for parent in path.ancestors().skip(1) {
        if parent == app.dir {
            break;
        }
        if parent.parent().is_some() && checked_child(parent)?.is_some_and(|m| !m.is_dir()) {
            return Err(invalid(parent, "配置文件的父路径必须是文件夹"));
        }
    }
    if checked_child(&path)?.is_some_and(|m| !m.is_file()) {
        return Err(invalid(&path, "配置文件必须是普通文件"));
    }
    Ok(path)
}
pub(crate) fn config<'a>(app: &'a App, id: &str) -> Result<&'a ConfigFile> {
    app.manifest
        .config
        .iter()
        .find(|c| c.id == id)
        .ok_or_else(|| invalid(&app.dir, format!("没有配置文件「{id}」")))
}
fn setting<'a>(app: &'a App, id: &str) -> Result<&'a Setting> {
    app.manifest
        .setting
        .iter()
        .find(|s| s.id == id)
        .ok_or_else(|| invalid(&app.dir, format!("没有设置项「{id}」")))
}
pub(crate) fn read(path: &Path) -> Result<Option<String>> {
    match fs::read_to_string(path) {
        Ok(t) => Ok(Some(t)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(io_error(path)(e)),
    }
}
pub(crate) fn parse(path: &Path, c: &ConfigFile, text: Option<&str>) -> Result<Document> {
    Document::parse(&c.format, text).map_err(|e| invalid(path, e))
}
// 只用于展示和开关状态。配置方案仍通过 Document::get 读取文件原值。
fn effective(doc: Option<&Document>, s: &Setting) -> (Value, bool) {
    if s.kind == Kind::Hotkey {
        let lookup = doc.and_then(|d| d.lookup(s));
        return match (lookup, &s.default) {
            (Some(Err(_)), _) => (Value::Null, false),
            (None | Some(Ok(Value::Null)), Some(default)) => (default.clone(), true),
            (None | Some(Ok(Value::Null)), None) => (Value::Array(vec![]), false),
            (Some(Ok(value)), _) => (value, false),
        };
    }
    let Some(default) = &s.default else {
        // 旧清单照常显示能读出的原值。
        return (doc.and_then(|d| d.get(s)).unwrap_or(Value::Null), false);
    };
    match doc.and_then(|d| d.lookup(s)) {
        Some(Err(_)) => (Value::Null, false),
        None | Some(Ok(Value::Null)) => (default.clone(), true),
        // 只核对类型，范围和选项由体检报告，保留能读出的实际值。
        Some(Ok(value)) => {
            let readable = match s.kind {
                Kind::Bool => value.is_boolean(),
                Kind::Number => value.is_number(),
                Kind::Text => value.is_string(),
                Kind::Select => value.is_boolean() || value.is_number() || value.is_string(),
                Kind::Hotkey => value.is_array(),
            };
            (if readable { value } else { Value::Null }, false)
        }
    }
}

pub(crate) fn boolean(app: &App, id: &str) -> Result<Option<bool>> {
    let s = setting(app, id)?;
    let c = config(app, &s.config)?;
    let path = config_path(app, c)?;
    let text = read(&path)?;
    let doc = text
        .as_deref()
        .map(|text| parse(&path, c, Some(text)))
        .transpose()?;
    Ok(effective(doc.as_ref(), s).0.as_bool())
}
pub fn describe(home: &Home, id: &str) -> Result<AppSettings> {
    describe_with_host(home, &SystemHost, id)
}
pub fn describe_with_host(home: &Home, host: &dyn Host, id: &str) -> Result<AppSettings> {
    let app = registry::info(home, id)?;
    let m = &app.manifest;
    let mut configs = vec![];
    for c in &m.config {
        let mut path = PathBuf::from(c.path.replace('/', std::path::MAIN_SEPARATOR_STR));
        let mut exists = false;
        let result = (|| {
            path = config_path(&app, c)?;
            exists = path.try_exists().map_err(io_error(&path))?;
            if !exists || !m.setting.iter().any(|s| s.config == c.id) {
                return Ok(None);
            }
            parse(&path, c, read(&path)?.as_deref()).map(Some)
        })();
        let (doc, error) = match result {
            Ok(d) => (d, None),
            Err(e) => (None, Some(e.to_string())),
        };
        let settings = m
            .setting
            .iter()
            .enumerate()
            .filter(|(_, s)| s.config == c.id)
            .map(|(order, s)| {
                let (value, is_default) = if error.is_some() {
                    (Value::Null, false)
                } else {
                    effective(doc.as_ref(), s)
                };
                SettingView {
                    order,
                    id: s.id.clone(),
                    label: s.label.clone(),
                    help: s.help.clone(),
                    group: s.group.clone(),
                    kind: s.kind,
                    min: s.min,
                    max: s.max,
                    options: s.options.clone(),
                    apply: s.apply.unwrap_or(c.apply),
                    value,
                    is_default,
                }
            })
            .collect();
        configs.push(ConfigView {
            id: c.id.clone(),
            path,
            format: c.format.clone(),
            exists,
            settings,
            error,
        });
    }
    let toggles = m
        .toggle
        .iter()
        .map(|t| toggle::view(&app, host, t))
        .collect();
    let actions = m
        .action
        .iter()
        .map(|a| ActionView {
            id: a.id.clone(),
            label: a.label.clone(),
            help: a.help.clone(),
            group: a.group.clone(),
        })
        .collect();
    Ok(AppSettings {
        configs,
        toggles,
        actions,
    })
}
pub fn read_raw(home: &Home, id: &str, key: &str) -> Result<String> {
    let app = registry::info(home, id)?;
    let path = config_path(&app, config(&app, key)?)?;
    fs::read_to_string(&path).map_err(io_error(&path))
}
pub fn write_raw(home: &Home, id: &str, key: &str, text: &str) -> Result<SetOutcome> {
    activity::tracked(home, id, "write_config", key, || {
        let app = registry::info(home, id)?;
        replace(home, &app, config(&app, key)?, text)
    })
}
pub(crate) fn replace(home: &Home, app: &App, c: &ConfigFile, text: &str) -> Result<SetOutcome> {
    write(home, &SystemHost, app, c, c.apply, |_, _| {
        Ok(text.to_owned())
    })
}
pub fn set(home: &Home, id: &str, key: &str, value: Value) -> Result<SetOutcome> {
    set_with_host(home, &SystemHost, id, key, value)
}
pub fn set_with_host(
    home: &Home,
    host: &dyn Host,
    id: &str,
    key: &str,
    value: Value,
) -> Result<SetOutcome> {
    activity::tracked(home, id, "set_setting", key, || {
        edit(home, host, &registry::info(home, id)?, key, value)
    })
}
pub(crate) fn problem(s: &Setting, v: &Value) -> Option<&'static str> {
    match s.kind {
        Kind::Bool if !v.is_boolean() => Some("应为布尔值"),
        Kind::Text if !v.is_string() => Some("应为文本"),
        Kind::Select if !s.options.iter().any(|o| o.value == *v) => Some("不在可选值中"),
        Kind::Number => match v.as_f64() {
            None => Some("应为数字"),
            Some(n)
                if !n.is_finite()
                    || s.min.is_some_and(|m| n < m)
                    || s.max.is_some_and(|m| n > m) =>
            {
                Some("数值越界")
            }
            _ => None,
        },
        Kind::Hotkey => {
            let Some(items) = v.as_array() else {
                return Some("应为快捷键文本数组");
            };
            if s.hotkey_format() != HotkeyFormat::PortableList && items.len() > 1 {
                return Some("最多一组按键组合");
            }
            for item in items {
                let Some(text) = item.as_str() else {
                    return Some("应为快捷键文本数组");
                };
                if crate::hotkeys::Combo::parse(text).is_err() {
                    return Some("按键组合无效");
                }
            }
            None
        }
        _ => None,
    }
}

pub(crate) fn edit(
    home: &Home,
    host: &dyn Host,
    app: &App,
    key: &str,
    value: Value,
) -> Result<SetOutcome> {
    let s = setting(app, key)?;
    let c = config(app, &s.config)?;
    if let Some(reason) = problem(s, &value) {
        return Err(invalid(
            &config_path(app, c)?,
            format!("设置项「{key}」{reason}"),
        ));
    }
    write(
        home,
        host,
        app,
        c,
        s.apply.unwrap_or(c.apply),
        |path, old| {
            let text = parse(path, c, old)?
                .edit(s, value, old)
                .map_err(|e| invalid(path, e))?;
            Ok(text)
        },
    )
}
fn write(
    home: &Home,
    host: &dyn Host,
    app: &App,
    c: &ConfigFile,
    apply: Apply,
    render: impl FnOnce(&Path, Option<&str>) -> Result<String>,
) -> Result<SetOutcome> {
    let _guard = lock(app)?;
    write_locked(home, host, app, c, apply, render)
}
pub(crate) fn lock(app: &App) -> Result<fs::File> {
    let lock = app.dir.join("settings.lock");
    checked_child(&lock)?;
    let guard = fs::File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(&lock)
        .map_err(io_error(&lock))?;
    guard.lock().map_err(io_error(&lock))?;
    Ok(guard)
}
pub(crate) fn write_locked(
    home: &Home,
    host: &dyn Host,
    app: &App,
    c: &ConfigFile,
    apply: Apply,
    render: impl FnOnce(&Path, Option<&str>) -> Result<String>,
) -> Result<SetOutcome> {
    let path = config_path(app, c)?;
    let old = read(&path)?;
    let text = render(&path, old.as_deref())?;
    parse(&path, c, Some(&text))?;
    let needs_restart = apply == Apply::Restart
        && (launch::try_status_with_host(home, host, &app.manifest.id)?.is_running()
            || toggle::running(app, host)?);
    let backup = old
        .as_ref()
        .map(|raw| backup::save(home, app, c, raw.as_bytes()))
        .transpose()?;
    let parent = path
        .parent()
        .ok_or_else(|| invalid(&path, "缺少父文件夹"))?;
    fs::create_dir_all(parent).map_err(io_error(parent))?;
    prefs::atomic_write(&path, &text)?;
    Ok(SetOutcome {
        needs_restart,
        backup,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures::*;
    use serde_json::json;

    #[test]
    fn 没写进文件时用默认值() {
        // 场景：四种格式缺文件、缺键或值为 null 时只读默认值，坏值和坏文件不回退（issue #017）
        let boolean = BOOL.replace("[[toggle]]", "default=true\n[[toggle]]");
        let number = format!("{RAW}{NUM}max=100\ndefault=42\n").replace(".json", ".toml");
        let select = format!("{INI}default='wifi'\n");
        let text = format!("{RAW}{NUM}default='早晨'\n")
            .replace(".json", ".yaml")
            .replace("number", "text");
        for (extra, file, missing, expected) in [
            (&boolean, "data.json", "{}", json!(true)),
            (&number, "data.toml", "[[items]]\nx=1\n", json!(42)),
            (&select, "ui.ini", "[connection]\nport=42\n", json!("wifi")),
            (&text, "data.yaml", "items: [{}]\n", json!("早晨")),
        ] {
            let (_tmp, h, dir) = app(extra);
            let path = dir.join("config").join(file);
            let read_setting = || {
                let view = describe(&h, "demo").unwrap();
                let c = &view.configs[0];
                assert_eq!(c.error, None);
                assert_eq!(c.settings[0].value, expected, "{file}");
                assert!(c.settings[0].is_default, "{file}");
            };
            read_setting();
            assert!(!path.try_exists().unwrap());
            fs::write(&path, missing).unwrap();
            read_setting();
            assert_eq!(fs::read(&path).unwrap(), missing.as_bytes());
        }

        let ini = boolean
            .replace("data.json", "data.ini")
            .replace("key=\"visible\"", "key=\"ui.visible\"");
        for (extra, contents, value, default, error) in [
            (&boolean, r#"{"visible":null}"#, json!(true), true, false),
            (&boolean, r#"{"visible":"yes"}"#, Value::Null, false, false),
            (&boolean, "{", Value::Null, false, true),
            (&ini, "[ui]\nvisible=unknown\n", Value::Null, false, false),
            (&number, "[[items]]\nn=nan\n", Value::Null, false, false),
            (&number, "[[items]]\nn=101\n", json!(101), false, false),
            (&text, "items: [{n: null}]\n", json!("早晨"), true, false),
        ] {
            let (_tmp, h, _) = app(extra);
            let path = describe(&h, "demo").unwrap().configs.remove(0).path;
            fs::write(&path, contents).unwrap();
            let view = describe(&h, "demo").unwrap();
            let c = &view.configs[0];
            assert_eq!(c.error.is_some(), error);
            assert_eq!(c.settings[0].value, value, "{contents}");
            assert_eq!(c.settings[0].is_default, default, "{contents}");
            assert_eq!(fs::read(path).unwrap(), contents.as_bytes());
        }
    }

    #[test]
    fn 配置方案只看写进文件的值() {
        // 场景：设置项和关联开关仅有默认值时导出为空，预览相同值仍需写入（issue #017）
        use crate::profile;
        let (_tmp, h, _) = app(&BOOL.replace("[[toggle]]", "default=true\n[[toggle]]"));
        let exported = profile::export(&h, "demo", "示例", "", None).unwrap();
        let mut plan = profile::parse(&exported).unwrap();
        assert!(plan.settings.is_empty());
        assert!(plan.toggles.is_empty());
        plan.settings.insert("visible".into(), json!(true));
        let rows = profile::preview(&h, "demo", &plan).unwrap();
        assert_eq!(rows[0].current, Value::Null);
        assert_eq!(rows[0].status, "change");
    }

    #[test]
    fn 改过后不再标默认() {
        // 场景：设置和关联开关都按默认值开启，关一次写入 false，重新读取不再标默认（issue #017）
        let (_tmp, h, _) = app(&BOOL.replace("[[toggle]]", "default=true\n[[toggle]]"));
        let before = describe(&h, "demo").unwrap();
        assert_eq!(before.toggles[0].state, "on");
        assert_eq!(before.configs[0].settings[0].value, true);
        set(&h, "demo", "visible", json!(false)).unwrap();
        let raw = read_raw(&h, "demo", "data").unwrap();
        assert_eq!(
            serde_json::from_str::<Value>(&raw).unwrap(),
            json!({"visible":false})
        );
        let after = describe(&h, "demo").unwrap();
        assert_eq!(after.toggles[0].state, "off");
        assert_eq!(after.configs[0].settings[0].value, false);
        assert!(!after.configs[0].settings[0].is_default);
    }

    #[test]
    fn 设置视图保留跨文件的声明顺序() {
        // 场景：清单先写第二个文件的设置，按文件归集后仍能还原设置的声明顺序。
        let (_tmp, h, _) = app(&format!(
            r#"{RAW}
[[config]]
id="other"
path="other.json"
[[setting]]
id="first"
label="第一项"
config="other"
key="x"
type="text"
[[setting]]
id="second"
label="第二项"
config="data"
key="y"
type="text"
"#
        ));
        let view = serde_json::to_value(describe(&h, "demo").unwrap()).unwrap();
        assert_eq!(view["configs"][0]["settings"][0]["order"], 1);
        assert_eq!(view["configs"][1]["settings"][0]["order"], 0);
    }

    #[test]
    fn 设置视图带分组() {
        // 场景：三种声明各有分组，设置视图给出去掉首尾空白的组名。
        let extra = BOOL.replace("[[setting]]", "[[setting]]\ngroup=' 显示选项 '");
        let (_tmp, h, _) = app(&format!(
            "{extra}group='控制'\n[[action]]\nid='reset'\nlabel='重置'\ngroup='维护'"
        ));
        let view = serde_json::to_value(describe(&h, "demo").unwrap()).unwrap();
        assert_eq!(view["toggles"][0]["group"], "控制");
        assert_eq!(view["configs"][0]["settings"][0]["group"], "显示选项");
        assert_eq!(view["actions"][0]["group"], "维护");
    }

    #[test]
    fn 写入超出范围被拒绝() {
        // 场景：数字上限为 240，写 999 被拒绝且不备份，写 240 成功（issue #011）
        let (_tmp, h, d) = app(&format!("{RAW}{NUM}max=240\n"));
        let path = d.join("config/data.json");
        let original = br#"{"items":[{"n":60}]}"#;
        fs::write(&path, original).unwrap();
        let error = set(&h, "demo", "num", json!(999)).unwrap_err().to_string();
        assert!(
            error.contains("num") && error.contains("数值越界"),
            "{error}"
        );
        assert_eq!(fs::read(&path).unwrap(), original);
        assert!(backup::list(&h, "demo", "data").unwrap().is_empty());
        set(&h, "demo", "num", json!(240)).unwrap();
        assert_eq!(
            describe(&h, "demo").unwrap().configs[0].settings[0].value,
            240
        );
    }

    #[test]
    fn 写入类型和可选值校验() {
        // 场景：下拉值不在选项内、布尔项写字符串或文本项写数字，提示原因并保留原文（issue #011）
        let text = NUM.replace("number", "text");
        let (_tmp, h, d) = app(&format!("{INI}{BOOL}{text}"));
        let data = br#"{"visible":true,"items":[{"n":"a"}]}"#;
        fs::write(d.join("config/ui.ini"), ORIGINAL).unwrap();
        fs::write(d.join("config/data.json"), data).unwrap();
        for (key, value, reason) in [
            ("mode", json!("none"), "不在可选值中"),
            ("visible", json!("true"), "应为布尔值"),
            ("num", json!(1), "应为文本"),
        ] {
            let error = set(&h, "demo", key, value).unwrap_err().to_string();
            assert!(error.contains(key) && error.contains(reason), "{error}");
            assert_eq!(
                fs::read(d.join("config/ui.ini")).unwrap(),
                ORIGINAL.as_bytes()
            );
            assert_eq!(fs::read(d.join("config/data.json")).unwrap(), data);
        }
    }

    #[test]
    fn 设置视图带上下限() {
        // 场景：序列化设置视图时返回数字上下限，未声明的字段显式为 null（issue #011）
        let (_tmp, h, _) = app(&format!("{BOOL}{NUM}min=0\nmax=240\n"));
        let view = json!(describe(&h, "demo").unwrap());
        let settings = &view["configs"][0]["settings"];
        assert_eq!(settings[1]["min"], json!(0.0));
        assert_eq!(settings[1]["max"], json!(240.0));
        assert_eq!(settings[0].get("min"), Some(&Value::Null));
        assert_eq!(settings[0].get("max"), Some(&Value::Null));
    }

    #[cfg(windows)]
    #[test]
    fn 配置路径统一反斜杠() {
        // 场景：Windows 展开含正斜杠的配置路径后，设置视图只使用反斜杠（issue #012）
        let (_tmp, h, _) = app(&RAW.replace("config/data.json", "{dir}/sub/c.json"));
        let view = describe(&h, "demo").unwrap();
        let path = view.configs[0].path.to_str().unwrap();
        assert!(!path.contains('/'));
        assert!(path.ends_with(r"sub\c.json"));
    }

    #[test]
    fn ini新增键保留注释() {
        // 场景：已有节缺键，紧随最后一个键插入并保留注释、空行和 CRLF（issue #013）
        let (_tmp, h, d) = app(INI);
        let path = d.join("config/ui.ini");
        let before = "; 开头\r\n[connection]\r\nx=1\r\n\r\nport = 42\r\n";
        let after = "; mode=保留\r\n\r\n[other]\r\nmode=keep\r\n";
        fs::write(&path, format!("{before}{after}")).unwrap();
        set(&h, "demo", "mode", json!("wifi")).unwrap();
        assert_eq!(
            fs::read(path).unwrap(),
            format!("{before}mode=wifi\r\n{after}").as_bytes()
        );
    }

    #[test]
    fn ini空节和末行可新增键() {
        // 场景：目标节只有注释或最后一行缺换行，保留 BOM 并补齐新键所在行（issue #013）
        let (_tmp, h, d) = app(INI);
        for (original, expected) in [
            (
                "\u{feff}[connection]\n; 注释\n[other]\n",
                "\u{feff}[connection]\nmode=wifi\n; 注释\n[other]\n",
            ),
            (
                "[connection]\r\nport: 42",
                "[connection]\r\nport: 42\r\nmode=wifi\r\n",
            ),
        ] {
            fs::write(d.join("config/ui.ini"), original).unwrap();
            set(&h, "demo", "mode", json!("wifi")).unwrap();
            assert_eq!(read_raw(&h, "demo", "ui").unwrap(), expected);
        }
    }

    #[test]
    fn ini新增键回读不一致拒绝写入() {
        // 场景：数字和文本选项写成相同原文，回读类型不符时拒绝写入且不备份（issue #013）
        let extra = INI.replace("\"wired\"", "1").replace("\"wifi\"", "\"1\"");
        let (_tmp, h, d) = app(&extra);
        fs::write(d.join("config/ui.ini"), "[connection]\n").unwrap();
        let error = set(&h, "demo", "mode", json!("1")).unwrap_err().to_string();
        assert!(error.contains("mode"), "{error}");
        assert_eq!(read_raw(&h, "demo", "ui").unwrap(), "[connection]\n");
        assert!(backup::list(&h, "demo", "ui").unwrap().is_empty());
    }

    #[test]
    fn ini新增节追加到末尾() {
        // 场景：缺少目标节，原文有无末尾换行都保留并在空行后追加新节和键（issue #013）
        let (_tmp, h, d) = app(INI);
        let path = d.join("config/ui.ini");
        for original in ["; 说明\n[other]\nx = 1", "; 说明\n[other]\nx = 1\n"] {
            fs::write(&path, original).unwrap();
            set(&h, "demo", "mode", json!("wifi")).unwrap();
            assert_eq!(
                fs::read(&path).unwrap(),
                "; 说明\n[other]\nx = 1\n\n[connection]\nmode=wifi\n".as_bytes()
            );
        }
    }

    #[test]
    fn 读取yaml各类标量() {
        // 场景：读取嵌套映射与序列，区分数字、布尔值、引号字符串、空值和普通文本
        let mut extra = RAW.replace(".json", ".yaml");
        for (i, key) in [
            "enabled",
            "items.0.n",
            "items.1.n",
            "q",
            "name",
            "empty",
            "nil",
            "none",
            "time",
            "quoted",
            "off",
        ]
        .iter()
        .enumerate()
        {
            extra.push_str(&format!(
                "[[setting]]\nid='s{i}'\nconfig='data'\nlabel='测试'\ntype='text'\nkey='{key}'\n"
            ));
        }
        let (_tmp, h, d) = app(&extra);
        fs::write(d.join("config/data.yaml"), "enabled: true\nitems:\n  - n: -2\n  - n: 2.5\nq: 'true'\nname: 早晨\nempty: \nnil: ~\nnone: null\ntime: 1.00:00:00\nquoted: \"123\"\noff: false\n").unwrap();
        let view = describe(&h, "demo").unwrap();
        let c = &view.configs[0];
        assert_eq!(c.error, None);
        let values: Vec<_> = c.settings.iter().map(|s| &s.value).collect();
        assert_eq!(
            json!(values),
            json!([
                true,
                -2,
                2.5,
                "true",
                "早晨",
                null,
                null,
                null,
                "1.00:00:00",
                "123",
                false
            ])
        );
    }

    #[test]
    fn 改yaml只动目标值() {
        // 场景：带 BOM、中文和 CRLF 的配置修改布尔值，连行尾注释和其他值的写法都不变
        let (_tmp, h, d) = app(&BOOL.replace(".json", ".yaml"));
        let path = d.join("config/data.yaml");
        let before = "\u{feff}名称: 日夜\r\nSunrise: 2026-04-09T07:00:00.0000000\r\nPollingCooldownTimeSpan: 1.00:00:00\r\nother: false\r\n";
        let after = "  # 显示\r\nDarkThemePath: \r\nLightHex: ''\r\nApplyFlags: []\r\n";
        fs::write(&path, format!("{before}visible: false{after}")).unwrap();
        set(&h, "demo", "visible", json!(true)).unwrap();
        assert_eq!(
            fs::read(path).unwrap(),
            format!("{before}visible: true{after}").as_bytes()
        );
    }

    #[test]
    fn yaml字符串必要时加引号() {
        // 场景：从空值开始连续写入易混淆或含特殊字符的文本，双引号转义后读回原字符串
        let extra = format!("{RAW}{NUM}")
            .replace(".json", ".yaml")
            .replace("number", "text");
        let (_tmp, h, d) = app(&extra);
        fs::write(d.join("config/data.yaml"), "items:\n  - n: \nnext: 保留\n").unwrap();
        for (value, expected) in [
            ("true", "\"true\""),
            ("123", "\"123\""),
            ("", "\"\""),
            ("a: b # c", "\"a: b # c\""),
            ("a\"b\nc\\", r#""a\"b\nc\\""#),
            ("NULL", "\"NULL\""),
            ("~", "\"~\""),
            ("0x10", "\"0x10\""),
            (".inf", "\".inf\""),
            ("1e3", "\"1e3\""),
            (" 前后 ", "\" 前后 \""),
            ("1e999", "\"1e999\""),
            ("0x10000000000000000", "\"0x10000000000000000\""),
            ("\u{7f}", r#""\u007f""#),
        ] {
            set(&h, "demo", "num", json!(value)).unwrap();
            let raw = read_raw(&h, "demo", "data").unwrap();
            assert_eq!(raw, format!("items:\n  - n: {expected}\nnext: 保留\n"));
            assert_eq!(
                describe(&h, "demo").unwrap().configs[0].settings[0].value,
                value
            );
        }
    }

    #[test]
    fn yaml引号后注释不变() {
        // 场景：引号中的井号和行尾注释都含引号，只替换字符串本身
        let extra = format!("{RAW}{NUM}")
            .replace(".json", ".yaml")
            .replace("number", "text");
        let (_tmp, h, d) = app(&extra);
        fs::write(
            d.join("config/data.yaml"),
            "items:\n  - n: 'a'' # b'  # '保留'\n",
        )
        .unwrap();
        set(&h, "demo", "num", json!("新值")).unwrap();
        assert_eq!(
            read_raw(&h, "demo", "data").unwrap(),
            "items:\n  - n: 新值  # '保留'\n"
        );
    }

    #[test]
    fn yaml空值和多行标量保留相邻内容() {
        // 场景：空值、块标量和行内序列更改数字，保留注释、相邻缩进与无关别名
        let (_tmp, h, d) = app(&format!("{RAW}{NUM}").replace(".json", ".yaml"));
        let path = d.join("config/data.yaml");
        for (raw, expected) in [
            ("items:\n  - n:", "items:\n  - n: 3"),
            ("items:\n  - n: # 原注释\n", "items:\n  - n: 3 # 原注释\n"),
            (
                "items:\n  - n: >-  # 原注释\n      abc\n",
                "items:\n  - n: 3  # 原注释\n",
            ),
            (
                "items:\n  - n: |\n      abc\n    other: 2\n",
                "items:\n  - n: 3\n    other: 2\n",
            ),
            (
                "x: &a 2\nitems: [{n: 1, y: *a}]",
                "x: &a 2\nitems: [{n: 3, y: *a}]",
            ),
        ] {
            fs::write(&path, raw).unwrap();
            set(&h, "demo", "num", json!(3)).unwrap();
            assert_eq!(fs::read_to_string(&path).unwrap(), expected);
        }
    }

    #[test]
    fn yaml下拉项() {
        // 场景：更换下拉项，普通字符串按原样写出并能读回
        let extra = INI
            .replace("ui.ini", "ui.yaml")
            .replace("connection.mode", "Mode")
            .replace("wired", "Switch")
            .replace("wifi", "AlwaysDark");
        let (_tmp, h, d) = app(&extra);
        fs::write(d.join("config/ui.yaml"), "Mode: Switch\n").unwrap();
        set(&h, "demo", "mode", json!("AlwaysDark")).unwrap();
        assert_eq!(read_raw(&h, "demo", "ui").unwrap(), "Mode: AlwaysDark\n");
        assert_eq!(
            describe(&h, "demo").unwrap().configs[0].settings[0].value,
            "AlwaysDark"
        );
    }

    #[test]
    fn yaml结构不符拒绝写入() {
        // 场景：缺键、跨标量、集合、多文档或锚点别名关联的路径不能修改，原文件不变
        let (_tmp, h, d) = app(&format!("{RAW}{NUM}").replace(".json", ".yaml"));
        let path = d.join("config/data.yaml");
        for raw in [
            "items: [{}]",
            "items: [1]",
            "items: [{n: {}}]",
            "items: [{n: []}]",
            "items: [{n: 1}]\n---\nx: 2",
            "items: [{n: &a 1}]\nx: *a",
            "x: &a 1\nitems: [{n: *a}]",
            "items: [&a {n: 1}]\nx: *a",
        ] {
            fs::write(&path, raw).unwrap();
            let err = set(&h, "demo", "num", json!(3)).unwrap_err().to_string();
            assert!(
                err.contains("与配置结构不符") || err.contains("无法保留原文修改 YAML 设置项"),
                "{err}"
            );
            assert_eq!(fs::read_to_string(&path).unwrap(), raw);
        }
        assert!(backup::list(&h, "demo", "data").unwrap().is_empty());
    }

    #[test]
    fn yaml写入有备份() {
        // 场景：修改 YAML 后按备份名还原，原文逐字节恢复
        let (_tmp, h, d) = app(&BOOL.replace(".json", ".yaml"));
        let raw = "visible: false\r\n";
        fs::write(d.join("config/data.yaml"), raw).unwrap();
        let copy = set(&h, "demo", "visible", json!(true))
            .unwrap()
            .backup
            .unwrap();
        backup::restore(&h, "demo", "data", &copy.name).unwrap();
        assert_eq!(read_raw(&h, "demo", "data").unwrap(), raw);
    }

    #[test]
    fn yaml原文写入校验() {
        // 场景：只声明 YAML 配置文件，拒绝写入语法错误的原文且保留原文件
        let (_tmp, h, _) = app(&RAW.replace(".json", ".yaml"));
        write_raw(&h, "demo", "data", "x: 1\n").unwrap();
        let err = write_raw(&h, "demo", "data", "x: [1,\n")
            .unwrap_err()
            .to_string();
        assert!(err.contains("YAML") && err.contains("data.yaml"), "{err}");
        assert_eq!(read_raw(&h, "demo", "data").unwrap(), "x: 1\n");
    }
    const INI: &str = r#"
[[config]]
id="ui"
path="{dir}/config/ui.ini"
[[setting]]
id="mode"
config="ui"
label="连接"
type="select"
key="connection.mode"
options=[{value="wired",label="有线"},{value="wifi",label="无线"}]
"#;
    const ORIGINAL: &str = "[connection]\nmode=wired\nport=42\n[other]\nmode=keep\n";
    #[test]
    fn 改ini设置先备份且只改这一项() {
        // 场景：修改 INI 下拉选项，备份原文并保留其余节和键
        let (_tmp, h, d) = app(INI);
        fs::write(d.join("config/ui.ini"), ORIGINAL).unwrap();
        let result = set(&h, "demo", "mode", json!("wifi")).unwrap();
        assert_eq!(
            fs::read_to_string(d.join("backups/ui").join(result.backup.unwrap().name)).unwrap(),
            ORIGINAL
        );
        let text = read_raw(&h, "demo", "ui").unwrap();
        assert!(
            text.contains("mode=wifi")
                && text.contains("port=42")
                && text.contains("[other]")
                && text.contains("mode=keep")
        );
    }
    #[test]
    fn 修改ini布尔值保留其他行和注释() {
        // 场景：带注释和同名键的 INI，开关使用自定义编码，保留无关行和原换行
        let extra = BOOL.replace("data.json", "data.ini").replace(
            "key=\"visible\"",
            "key=\"ui.visible\"\ntrue_value='1'\nfalse_value='0'",
        );
        let (_tmp, h, d) = app(&extra);
        fs::write(
            d.join("config/data.ini"),
            "; 示例\r\n[other]\r\nvisible=1\r\n[ui]\r\nvisible = 1\r\npath=C:\\foo\r\n",
        )
        .unwrap();
        assert_eq!(describe(&h, "demo").unwrap().toggles[0].state, "on");
        set(&h, "demo", "visible", json!(false)).unwrap();
        assert_eq!(
            read_raw(&h, "demo", "data").unwrap(),
            "; 示例\r\n[other]\r\nvisible=1\r\n[ui]\r\nvisible = 0\r\npath=C:\\foo\r\n"
        );
    }
    #[test]
    fn 拒绝配置相对路径越界() {
        // 场景：配置声明试图访问上级目录，读写都失败
        let (_tmp, h, d) = app(&RAW.replace("config/data.json", "../data.json"));
        fs::write(d.parent().unwrap().join("data.json"), "123").unwrap();
        assert!(read_raw(&h, "demo", "data").is_err());
        assert!(write_raw(&h, "demo", "data", "456").is_err());
    }
    const NUM: &str = r#"
[[setting]]
id="num"
config="data"
label="数字"
type="number"
key="items.0.n"
"#;
    #[test]
    fn 改json嵌套值保持键顺序() {
        // 场景：按数组下标修改嵌套字段，键顺序不变
        let (_tmp, h, _) = app(&format!("{RAW}{NUM}"));
        write_raw(&h, "demo", "data", r#"{"z":1,"items":[{"n":2}],"a":3}"#).unwrap();
        set(&h, "demo", "num", json!(9)).unwrap();
        let text = read_raw(&h, "demo", "data").unwrap();
        assert_eq!(
            serde_json::from_str::<Value>(&text).unwrap().to_string(),
            r#"{"z":1,"items":[{"n":9}],"a":3}"#
        );
    }
    #[test]
    fn 改toml保留注释() {
        // 场景：改 TOML 数组表中的数字，保留行尾注释与空格
        let (_tmp, h, _) = app(&format!("{RAW}{NUM}").replace(".json", ".toml"));
        write_raw(&h, "demo", "data", "[[items]]\nn  =  2 # 说明\n").unwrap();
        set(&h, "demo", "num", json!(3)).unwrap();
        assert_eq!(
            read_raw(&h, "demo", "data").unwrap(),
            "[[items]]\nn  =  3 # 说明\n"
        );
    }
    #[test]
    fn 非法值被拒绝且文件不变() {
        // 场景：选项不存在或类型错误，拒绝写入
        let (_tmp, h, d) = app(INI);
        fs::write(d.join("config/ui.ini"), ORIGINAL).unwrap();
        for value in [json!("none"), json!(false)] {
            assert!(set(&h, "demo", "mode", value).is_err());
        }
        assert_eq!(read_raw(&h, "demo", "ui").unwrap(), ORIGINAL);
    }
    #[test]
    fn 写入格式错误的原文被拒绝() {
        // 场景：原文格式错误，保留原文件
        let (_tmp, h, _) = app(RAW);
        write_raw(&h, "demo", "data", "{}").unwrap();
        assert!(write_raw(&h, "demo", "data", "{").is_err());
        assert_eq!(read_raw(&h, "demo", "data").unwrap(), "{}");
    }
    #[test]
    fn 没有设置项时可读写原文() {
        // 场景：只声明配置文件，首次写入创建文件，再写先备份
        let (_tmp, h, _) = app(RAW);
        assert!(
            write_raw(&h, "demo", "data", "{}")
                .unwrap()
                .backup
                .is_none()
        );
        assert!(
            write_raw(&h, "demo", "data", "[]")
                .unwrap()
                .backup
                .is_some()
        );
        assert_eq!(read_raw(&h, "demo", "data").unwrap(), "[]");
    }
    #[test]
    fn 外部运行时改重启项提示重启() {
        // 场景：没有进程开关，外部正在运行，修改重启项应提示重启（issue #004）
        let extra = BOOL.replace("type=\"bool\"", "type=\"bool\"\napply=\"restart\"");
        let (_tmp, h, _) = app(&extra);
        let host = crate::toggle::tests::Fake::new(true, false);
        let result = set_with_host(&h, &host, "demo", "visible", json!(true)).unwrap();
        assert!(result.needs_restart);
    }
    #[test]
    fn 重启项在运行时提示需要重启() {
        // 场景：外部进程运行时提示重启，未运行或热更新时无需重启
        use crate::toggle::tests::{Fake, PROCESS};
        for (running, apply, expected) in [
            (true, "restart", true),
            (false, "restart", false),
            (true, "hot", false),
        ] {
            let extra = BOOL.replace(
                "type=\"bool\"",
                &format!("type=\"bool\"\napply=\"{apply}\""),
            );
            let (_tmp, h, _) = app(&format!("{extra}{PROCESS}"));
            let host = Fake::new(running, false);
            assert_eq!(
                set_with_host(&h, &host, "demo", "visible", json!(true))
                    .unwrap()
                    .needs_restart,
                expected
            );
        }
    }
}
