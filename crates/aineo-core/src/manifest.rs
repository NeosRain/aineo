use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Serialize, Deserialize)]
pub struct Manifest {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub catalog: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub tray: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub api: Option<Api>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub migrate: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub migrated_from: Option<PathBuf>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub com: Vec<Component>,
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub description: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub homepage: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ui: Option<Ui>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    pub run: Run,
    pub source: Source,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub config: Vec<ConfigFile>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub setting: Vec<Setting>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub toggle: Vec<Toggle>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub action: Vec<Action>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hotkey: Vec<Hotkey>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Component {
    pub dll: PathBuf,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Api {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub kinds: Vec<crate::api::Kind>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base_env: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key_env: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model_env: Option<String>,
}

impl Api {
    pub fn accepts(&self, kind: crate::api::Kind) -> bool {
        self.kinds.is_empty() || self.kinds.contains(&kind)
    }
    pub fn names(&self) -> [&str; 3] {
        [
            self.base_env.as_deref().unwrap_or("AINEO_API_BASE"),
            self.key_env.as_deref().unwrap_or("AINEO_API_KEY"),
            self.model_env.as_deref().unwrap_or("AINEO_API_MODEL"),
        ]
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Run {
    pub program: String,
    #[serde(default)]
    pub args: Vec<String>,
    pub cwd: PathBuf,
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Source {
    Local {
        path: PathBuf,
    },
    Copy,
    GithubRelease {
        repo: String,
        tag: String,
        asset: String,
        sha256: String,
        verified: bool,
    },
    Git {
        url: String,
        rev: String,
    },
}

impl Source {
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Local { .. } => "local",
            Self::Copy => "copy",
            Self::GithubRelease { .. } => "github-release",
            Self::Git { .. } => "git",
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Ui {
    pub url: String,
    #[serde(default)]
    pub auto_open: bool,
}

fn web_uri(url: &str, label: &str) -> Result<ureq::http::Uri, String> {
    let uri = url
        .parse::<ureq::http::Uri>()
        .map_err(|_| format!("{label}地址无效，请使用 HTTP 或 HTTPS 网址"))?;
    if !matches!(uri.scheme_str(), Some("http" | "https")) || uri.host().is_none_or(str::is_empty) {
        return Err(format!("{label}必须是 HTTP 或 HTTPS 网址"));
    }
    Ok(uri)
}

impl Ui {
    pub(crate) fn uri(&self) -> Result<ureq::http::Uri, String> {
        let uri = web_uri(&self.url, "界面")?;
        let authority = uri.authority().expect("已校验主机名");
        if authority.as_str().contains('@') {
            return Err("界面地址不能包含用户名或密码".into());
        }
        if let Some(host) = authority.host().strip_prefix('[')
            && host
                .strip_suffix(']')
                .is_none_or(|ip| ip.parse::<std::net::Ipv6Addr>().is_err())
        {
            return Err("界面地址的 IPv6 主机无效".into());
        }
        // 无效的显式端口和省略端口都会返回 None，不能把前者当成默认端口。
        if authority.port_u16().is_none() && authority.as_str() != authority.host() {
            return Err("界面地址的端口无效".into());
        }
        Ok(uri)
    }
}

impl Manifest {
    pub(crate) fn parse(text: &str, folder: &str) -> Result<Self, String> {
        let manifest: Self = toml::from_str(text).map_err(|e| {
            let position = e.span().map_or_else(String::new, |span| {
                let line = 1 + text.as_bytes()[..span.start]
                    .iter()
                    .filter(|&&b| b == b'\n')
                    .count();
                format!("第 {line} 行，")
            });
            format!("清单格式错误：{position}{}", e.message())
        })?;
        manifest.checked(folder)
    }

    pub(crate) fn checked(self, folder: &str) -> Result<Self, String> {
        let mut manifest = self;
        if !crate::id::is_valid_id(&manifest.id) || manifest.id != folder {
            return Err(format!(
                "软件 ID「{}」不合法或与文件夹名不一致",
                manifest.id
            ));
        }
        if manifest.run.program.trim().is_empty() {
            return Err("入口 run.program 不能为空".into());
        }
        if let Some(url) = &manifest.homepage {
            web_uri(url, "主页")?;
        }
        if let Some(ui) = &manifest.ui {
            ui.uri()?;
        }
        if let Some(api) = &manifest.api {
            let names = api.names();
            for (i, name) in names.iter().enumerate() {
                if name.trim().is_empty()
                    || (manifest.tray && name.eq_ignore_ascii_case("AINEO_TRAY"))
                    || name.contains(['=', '\0'])
                    || names[..i].iter().any(|v| v.eq_ignore_ascii_case(name))
                {
                    return Err("API 环境变量名无效或重复".into());
                }
            }
        }
        manifest.validate()?;
        Ok(manifest)
    }
}
#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Hash)]
#[serde(rename_all = "lowercase")]
pub enum Apply {
    Hot,
    Restart,
}
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ConfigFile {
    pub id: String,
    pub path: String,
    #[serde(default)]
    pub format: String,
    #[serde(default = "restart")]
    pub apply: Apply,
}
#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Hash)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Bool,
    Text,
    Number,
    Select,
    Hotkey,
}
#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[serde(rename_all = "kebab-case")]
pub enum HotkeyFormat {
    #[default]
    Text,
    PortableList,
    Hotkeyf,
}
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Choice {
    pub value: serde_json::Value,
    pub label: String,
}
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Setting {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    pub id: String,
    pub label: String,
    pub help: Option<String>,
    pub config: String,
    pub key: String,
    #[serde(rename = "type")]
    pub kind: Kind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<Choice>,
    pub apply: Option<Apply>,
    pub true_value: Option<String>,
    pub false_value: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hotkey_format: Option<HotkeyFormat>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub enabled_by: Option<String>,
}
#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Hash)]
#[serde(rename_all = "lowercase")]
pub enum Control {
    Setting,
    Process,
    Autostart,
}
#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "snake_case")]
pub enum Autostart {
    Aineo(String),
    Schtask(String),
    RunKey(String),
}
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Toggle {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    pub id: String,
    pub label: String,
    pub help: Option<String>,
    pub controls: Vec<Control>,
    pub setting: Option<String>,
    pub process: Option<String>,
    pub process_args: Option<Vec<String>>,
    pub autostart: Option<Autostart>,
}
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Action {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    pub id: String,
    pub label: String,
    pub help: Option<String>,
    pub program: Option<String>,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default = "timeout")]
    pub timeout_secs: u64,
}
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Hotkey {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    pub id: String,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub help: Option<String>,
    pub keys: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub enabled_by: Option<String>,
}
fn timeout() -> u64 {
    60
}
fn restart() -> Apply {
    Apply::Restart
}
impl Setting {
    pub fn hotkey_format(&self) -> HotkeyFormat {
        self.hotkey_format.unwrap_or_default()
    }

    pub fn bool_text(&self, on: bool) -> &str {
        if on {
            self.true_value.as_deref().unwrap_or("true")
        } else {
            self.false_value.as_deref().unwrap_or("false")
        }
    }
}

impl Manifest {
    fn validate(&mut self) -> Result<(), String> {
        for c in &self.com {
            if !c
                .dll
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("dll"))
                || c.dll
                    .components()
                    .any(|p| !matches!(p, std::path::Component::Normal(_)))
                || c.dll.to_string_lossy().contains(':')
            {
                return Err(format!(
                    "系统登记需要软件内的相对 DLL 路径「{}」",
                    c.dll.display()
                ));
            }
        }
        use std::collections::HashSet;
        let mut ids = HashSet::new();
        for id in self
            .config
            .iter()
            .map(|x| &x.id)
            .chain(self.setting.iter().map(|x| &x.id))
            .chain(self.toggle.iter().map(|x| &x.id))
            .chain(self.action.iter().map(|x| &x.id))
            .chain(self.hotkey.iter().map(|x| &x.id))
        {
            if !crate::id::is_valid_id(id) || !ids.insert(id) {
                return Err(format!("设置声明的 ID「{id}」不合法或重复"));
            }
        }
        for (id, group) in self
            .setting
            .iter_mut()
            .map(|s| (&s.id, &mut s.group))
            .chain(self.toggle.iter_mut().map(|t| (&t.id, &mut t.group)))
            .chain(self.action.iter_mut().map(|a| (&a.id, &mut a.group)))
            .chain(self.hotkey.iter_mut().map(|h| (&h.id, &mut h.group)))
        {
            if let Some(name) = group {
                *name = name.trim().to_owned();
                if name.is_empty() {
                    return Err(format!("「{id}」的分组不能为空"));
                }
            }
        }
        for c in &mut self.config {
            if c.format.is_empty() {
                c.format = std::path::Path::new(&c.path)
                    .extension()
                    .and_then(|x| x.to_str())
                    .unwrap_or_default()
                    .to_ascii_lowercase();
                if c.format == "yml" {
                    c.format = "yaml".into();
                }
            }
            if c.path.trim().is_empty()
                || !matches!(c.format.as_str(), "ini" | "json" | "toml" | "yaml")
            {
                return Err(format!("配置文件「{}」的路径或格式无效", c.id));
            }
        }
        for s in &self.setting {
            let c = self
                .config
                .iter()
                .find(|c| c.id == s.config)
                .ok_or_else(|| format!("设置项「{}」引用不存在的配置文件「{}」", s.id, s.config))?;
            if s.key.split('.').any(str::is_empty) || (c.format == "ini" && !s.key.contains('.')) {
                return Err(format!("设置项「{}」的键路径无效", s.id));
            }
            if s.kind == Kind::Select
                && (s.options.is_empty()
                    || s.options.iter().any(|o| {
                        !(o.value.is_boolean() || o.value.is_number() || o.value.is_string())
                    }))
            {
                return Err(format!("设置项「{}」需要有效选项", s.id));
            }
            if s.kind == Kind::Bool && s.bool_text(true) == s.bool_text(false) {
                return Err(format!("设置项「{}」的布尔值不能相同", s.id));
            }
            if s.kind != Kind::Hotkey && s.hotkey_format.is_some() {
                return Err(format!(
                    "设置项「{}」不是快捷键类型，不能写 hotkey_format",
                    s.id
                ));
            }
            if s.kind != Kind::Hotkey && s.enabled_by.is_some() {
                return Err(format!(
                    "设置项「{}」不是快捷键类型，不能写 enabled_by",
                    s.id
                ));
            }
            if s.kind == Kind::Hotkey {
                if s.hotkey_format() == HotkeyFormat::PortableList && c.format != "json" {
                    return Err(format!(
                        "设置项「{}」的 hotkey_format=portable-list 只能用于 JSON 配置",
                        s.id
                    ));
                }
                if let Some(target) = &s.enabled_by {
                    match self.setting.iter().find(|t| &t.id == target) {
                        None => {
                            return Err(format!(
                                "设置项「{}」的 enabled_by 引用了不存在的设置项「{target}」",
                                s.id
                            ));
                        }
                        Some(t) if t.kind != Kind::Bool => {
                            return Err(format!(
                                "设置项「{}」的 enabled_by 必须引用布尔设置项「{target}」",
                                s.id
                            ));
                        }
                        Some(_) => {}
                    }
                }
            }
            if let Some(value) = &s.default
                && let Some(reason) = crate::settings::problem(s, value)
            {
                return Err(format!("设置项「{}」的默认值{reason}", s.id));
            }
        }
        for t in &self.toggle {
            if t.process_args.is_some() && t.process.is_none() {
                return Err(format!(
                    "开关「{}」声明 process_args 时必须指定 process",
                    t.id
                ));
            }
            if t.controls.is_empty()
                || t.controls.iter().collect::<HashSet<_>>().len() != t.controls.len()
            {
                return Err(format!("开关「{}」控制项为空或重复", t.id));
            }
            if (t.controls.contains(&Control::Setting) || t.setting.is_some())
                && !self
                    .setting
                    .iter()
                    .any(|s| Some(&s.id) == t.setting.as_ref() && s.kind == Kind::Bool)
            {
                return Err(format!("开关「{}」必须引用布尔设置项", t.id));
            }
            if (t.controls.contains(&Control::Autostart) && t.autostart.is_none())
                || matches!(&t.autostart,Some(Autostart::Schtask(n)|Autostart::RunKey(n)) if n.trim().is_empty())
                || matches!(&t.autostart,Some(Autostart::Aineo(id)) if id != &self.id)
                || t.process.as_ref().is_some_and(|p| p.trim().is_empty())
            {
                return Err(format!("开关「{}」的自启或进程声明无效", t.id));
            }
        }
        for a in &self.action {
            if a.timeout_secs == 0 || a.program.as_ref().is_some_and(|p| p.trim().is_empty()) {
                return Err(format!("操作「{}」的超时或程序无效", a.id));
            }
        }
        for h in &self.hotkey {
            if h.keys.trim().is_empty() {
                return Err(format!("固定快捷键「{}」的按键不能为空", h.id));
            }
            if let Err(reason) = crate::hotkeys::Combo::parse(&h.keys) {
                return Err(format!("固定快捷键「{}」的按键写法无效：{reason}", h.id));
            }
            if let Some(target) = &h.enabled_by {
                match self.setting.iter().find(|t| &t.id == target) {
                    None => {
                        return Err(format!(
                            "固定快捷键「{}」的 enabled_by 引用了不存在的设置项「{target}」",
                            h.id
                        ));
                    }
                    Some(t) if t.kind != Kind::Bool => {
                        return Err(format!(
                            "固定快捷键「{}」的 enabled_by 必须引用布尔设置项「{target}」",
                            h.id
                        ));
                    }
                    Some(_) => {}
                }
            }
        }
        for s in &mut self.setting {
            if s.kind == Kind::Hotkey
                && let Some(serde_json::Value::Array(items)) = &mut s.default
            {
                for item in items {
                    if let Some(text) = item.as_str()
                        && let Ok(combo) = crate::hotkeys::Combo::parse(text)
                    {
                        *item = serde_json::Value::String(combo.to_string());
                    }
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures::*;

    #[test]
    fn 默认值不合法时指出设置项() {
        // 场景：默认值类型不对、越界或不在选项里，清单指出设置项和原因，不显示原值（issue #017）
        for (kind, extra, raw, reason) in [
            ("bool", "", "'wrong-type'", "应为布尔值"),
            ("number", "max=10", "9876", "数值越界"),
            (
                "select",
                "options=[{value='a',label='甲'}]",
                "'invalid-option'",
                "不在可选值中",
            ),
        ] {
            let text = format!(
                "{BASE}{RAW}[[setting]]\nid='sample'\nconfig='data'\nkey='x'\nlabel='示例'\ntype='{kind}'\n{extra}\ndefault={raw}"
            );
            let err = Manifest::parse(&text, "demo").unwrap_err();
            assert!(
                err.contains(&format!("设置项「sample」的默认值{reason}")),
                "{err}"
            );
            assert!(!err.contains(raw.trim_matches('\'')));
        }
        let old = Manifest::parse(&format!("{BASE}{BOOL}"), "demo").unwrap();
        assert!(
            serde_json::to_value(old).unwrap()["setting"][0]
                .get("default")
                .is_none()
        );
    }

    #[test]
    fn 旧清单没有界面和分组照常解析() {
        // 场景：旧清单省略界面和分组，解析成功，三种视图都保留空分组字段。
        let (_tmp, h, _) = app(&format!("{BOOL}[[action]]\nid='reset'\nlabel='重置'\n"));
        let m = crate::registry::info(&h, "demo").unwrap().manifest;
        assert!(serde_json::to_value(m).unwrap()["ui"].is_null());
        let view = serde_json::to_value(crate::settings::describe(&h, "demo").unwrap()).unwrap();
        for item in [
            &view["configs"][0]["settings"][0],
            &view["toggles"][0],
            &view["actions"][0],
        ] {
            assert_eq!(item.get("group"), Some(&serde_json::Value::Null));
        }
    }

    #[test]
    fn 拒绝无效的界面地址和分组() {
        // 场景：界面不是 HTTP(S)、没有主机、带凭据或分组全是空白时拒绝清单。
        for url in [
            "file:///tmp/test",
            "http:///path",
            "https://:443",
            "http://[]/",
            "https://[xyz]/",
            "http://user@localhost",
            "https://user:pass@example.org",
            "http://localhost:99999",
        ] {
            let text = format!("{BASE}[ui]\nurl='{url}'");
            assert!(
                Manifest::parse(&text, "demo").unwrap_err().contains("界面"),
                "{url}"
            );
        }
        let valid = format!("{BASE}[ui]\nurl='https://[::1]:443/'");
        assert!(
            !Manifest::parse(&valid, "demo")
                .unwrap()
                .ui
                .unwrap()
                .auto_open
        );
        let text = format!("{BASE}{BOOL}[[action]]\nid='reset'\nlabel='重置'");
        for section in ["[[setting]]", "[[toggle]]", "[[action]]"] {
            let invalid = text.replace(section, &format!("{section}\ngroup='  '"));
            assert!(
                Manifest::parse(&invalid, "demo")
                    .unwrap_err()
                    .contains("分组")
            );
        }
    }

    #[test]
    fn 按扩展名推断yaml() {
        // 场景：两种 YAML 后缀都推断为 yaml，显式格式优先且错误拼写无效
        for ext in ["yaml", "yml", "YML"] {
            let text = format!("{BASE}{RAW}").replace(".json", &format!(".{ext}"));
            assert_eq!(
                Manifest::parse(&text, "demo").unwrap().config[0].format,
                "yaml"
            );
            assert!(
                Manifest::parse(&format!("{text}format='yamll'"), "demo")
                    .unwrap_err()
                    .contains("格式无效")
            );
        }
        assert_eq!(
            Manifest::parse(&format!("{BASE}{RAW}format='yaml'"), "demo")
                .unwrap()
                .config[0]
                .format,
            "yaml"
        );
    }
    #[test]
    fn 分类与主页字段() {
        // 场景：解析并输出主分类和主页，拒绝非 HTTP(S) 网址
        let text = format!("category='开发'\nhomepage='https://example.org/a'\n{BASE}");
        let m = Manifest::parse(&text, "demo").unwrap();
        let out = serde_json::to_value(m).unwrap();
        assert_eq!(out["category"], "开发");
        assert_eq!(out["homepage"], "https://example.org/a");
        assert!(Manifest::parse(&text.replace("https", "file"), "demo").is_err());
    }
    #[test]
    fn 旧清单没有新段照常解析() {
        // 场景：读取旧清单，设置、开关和操作都为空
        let (_tmp, h, _) = app("");
        let view = crate::settings::describe(&h, "demo").unwrap();
        assert!(view.configs.is_empty() && view.toggles.is_empty() && view.actions.is_empty());
    }
    #[test]
    fn 设置项引用不存在的配置文件时报错() {
        // 场景：清单引用未声明的配置文件，给出中文错误
        let text = format!("{BASE}{BOOL}").replace("config=\"data\"", "config=\"lost\"");
        let err = Manifest::parse(&text, "demo").unwrap_err();
        assert!(err.contains("配置文件") && err.contains("lost"));
    }
    #[test]
    fn 拒绝重复标识和非布尔开关() {
        // 场景：清单含重复配置或开关指向文本，解析失败
        for text in [
            format!("{BASE}{RAW}{RAW}"),
            format!("{BASE}{BOOL}").replace("bool", "text"),
        ] {
            assert!(Manifest::parse(&text, "demo").is_err());
        }
    }
}
