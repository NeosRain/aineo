//! 配置方案只引用清单声明的设置项和配置型开关，套用和撤回共用设置锁。
#[cfg(test)]
mod tests;
mod transaction;

pub(crate) use transaction::pinned;
pub use transaction::{Applied, apply, last, undo};

use crate::{
    home::Home,
    manifest::{Control, Kind, Setting},
    registry::{self, App, Result, invalid},
    settings,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{collections::BTreeMap, path::Path};

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    pub version: u32,
    pub app: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub settings: BTreeMap<String, Value>,
    #[serde(default)]
    pub toggles: BTreeMap<String, Value>,
}

impl Profile {
    pub fn to_text(&self) -> Result<String> {
        toml::to_string_pretty(self)
            .map_err(|e| invalid(Path::new(&self.app), format!("无法生成方案：{e}")))
    }
}

pub fn parse(text: &str) -> Result<Profile> {
    let path = Path::new(".aineo-profile");
    let p: Profile = toml::from_str(text.trim_start_matches('\u{feff}'))
        .map_err(|e| invalid(path, format!("方案格式错误：{}", e.message())))?;
    if p.version != 1 || !crate::id::is_valid_id(&p.app) {
        return Err(invalid(path, "方案版本或软件 ID 无效"));
    }
    Ok(p)
}

// API 连接与凭据不属于设置。也排除清单误声明为普通设置的常见敏感键。
fn shareable(s: &Setting) -> bool {
    ![&s.id, &s.key].iter().any(|name| {
        matches!(
            name.to_ascii_lowercase().as_str(),
            "connection" | "connections"
        ) || name.split('.').any(|part| {
            let k = part.to_ascii_lowercase().replace(['-', '_'], "");
            matches!(
                k.as_str(),
                "key"
                    | "api"
                    | "password"
                    | "secret"
                    | "token"
                    | "connectionid"
                    | "apibase"
                    | "apiurl"
                    | "apimodel"
            ) || k.ends_with("apikey")
                || k.ends_with("apiconnection")
                || k.ends_with("accesstoken")
        })
    })
}

fn targets(app: &App) -> BTreeMap<&str, (&Setting, &str)> {
    let mut items = BTreeMap::new();
    for s in app.manifest.setting.iter().filter(|s| shareable(s)) {
        items.insert(s.id.as_str(), (s, s.label.as_str()));
        for t in &app.manifest.toggle {
            if t.controls == [Control::Setting] && t.setting.as_ref() == Some(&s.id) {
                items.insert(t.id.as_str(), (s, t.label.as_str()));
            }
        }
    }
    items
}

fn values(app: &App, items: &BTreeMap<&str, (&Setting, &str)>) -> Result<BTreeMap<String, Value>> {
    let mut values = BTreeMap::new();
    for c in &app.manifest.config {
        let mut fields = items.values().filter(|(s, _)| s.config == c.id).peekable();
        if fields.peek().is_none() {
            continue;
        }
        let path = settings::config_path(app, c)?;
        let text = settings::read(&path)?;
        let doc = settings::parse(&path, c, text.as_deref())?;
        for (s, _) in fields {
            let v = doc
                .get(s)
                .filter(|v| v.is_string() || v.is_boolean() || v.is_number())
                .unwrap_or_default();
            values.insert(s.id.clone(), v);
        }
    }
    Ok(values)
}

pub fn export(
    home: &Home,
    id: &str,
    name: &str,
    description: &str,
    pick: Option<Vec<String>>,
) -> Result<String> {
    let app = registry::info(home, id)?;
    let mut items = targets(&app);
    if let Some(pick) = pick {
        items.retain(|key, _| pick.iter().any(|k| k == key));
    }
    let current = values(&app, &items)?;
    let mut p = Profile {
        version: 1,
        app: id.into(),
        name: name.into(),
        description: description.into(),
        settings: BTreeMap::new(),
        toggles: BTreeMap::new(),
    };
    for (key, (s, _)) in items {
        let v = &current[&s.id];
        if v.is_null() {
            continue;
        }
        if key == s.id {
            p.settings.insert(key.into(), v.clone());
        } else if v.is_boolean() {
            p.toggles.insert(key.into(), v.clone());
        }
    }
    p.to_text()
}

#[derive(Debug, Serialize)]
pub struct Row {
    #[serde(skip)]
    target: Option<String>,
    pub key: String,
    pub label: String,
    pub current: Value,
    pub wanted: Value,
    pub status: &'static str,
    pub reason: Option<String>,
}

fn problem(s: &Setting, v: &Value) -> Option<&'static str> {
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
        _ => None,
    }
}

fn compare(app: &App, p: &Profile) -> Result<Vec<Row>> {
    if p.version != 1 {
        return Err(invalid(&app.dir, "不支持的方案版本"));
    }
    let mut items = targets(app);
    items.retain(|k, (s, _)| {
        if *k == s.id {
            p.settings.contains_key(*k)
        } else {
            p.toggles.contains_key(*k)
        }
    });
    let current = values(app, &items)?;
    let mut rows = vec![];
    let mut chosen = BTreeMap::new();
    for (toggle, map) in [(false, &p.settings), (true, &p.toggles)] {
        for (key, wanted) in map {
            let mut row = Row {
                key: key.clone(),
                label: key.clone(),
                current: Value::Null,
                wanted: wanted.clone(),
                status: "skip",
                reason: None,
                target: None,
            };
            if let Some(&(s, label)) = items
                .get(key.as_str())
                .filter(|(s, _)| toggle == (s.id != *key))
            {
                row.current = current[&s.id].clone();
                row.label = label.into();
                if let Some(reason) = problem(s, wanted) {
                    row.reason = Some(reason.into());
                } else if chosen.get(&s.id).is_some_and(|v| *v != wanted) {
                    row.reason = Some("与同一设置项的目标值冲突".into());
                } else {
                    chosen.insert(&s.id, wanted);
                    row.target = Some(s.id.clone());
                    row.status = if row.current == *wanted {
                        "same"
                    } else {
                        "change"
                    };
                }
            } else {
                row.reason = Some(
                    if toggle {
                        "未知或非配置型开关"
                    } else {
                        "未知或不可分享的设置项"
                    }
                    .into(),
                );
            }
            rows.push(row);
        }
    }
    Ok(rows)
}

pub fn preview(home: &Home, id: &str, p: &Profile) -> Result<Vec<Row>> {
    compare(&registry::info(home, id)?, p)
}

pub fn candidates(home: &Home, p: &Profile) -> Vec<String> {
    let scan = registry::scan(home);
    for error in scan.errors {
        eprintln!("{}：{}", error.folder, error.reason);
    }
    let mut found = vec![];
    for app in scan.apps {
        let count = app
            .manifest
            .setting
            .iter()
            .filter(|s| shareable(s) && p.settings.contains_key(&s.id))
            .count();
        if count > 0 {
            found.push((std::cmp::Reverse(count), app.manifest.id));
        }
    }
    found.sort();
    found.into_iter().map(|(_, id)| id).collect()
}
