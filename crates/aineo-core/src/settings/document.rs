use super::yaml::Yaml;
use crate::manifest::{Kind, Setting};
use ini::Ini;
use serde_json::Value;
use toml_edit::{DocumentMut, Item, Value as Toml};

pub(crate) enum Document {
    Json(Value),
    Toml(DocumentMut),
    Ini(Ini),
    Yaml(Yaml),
}

fn text(v: &Value) -> String {
    v.as_str()
        .map(str::to_owned)
        .unwrap_or_else(|| v.to_string())
}
// rust-ini 不保留注释。已有键仅替换原文中的值，再由 rust-ini 确认命中了目标节和键。
fn replace_ini(
    source: &str,
    section: &str,
    key: &str,
    old: &str,
    new: &str,
) -> Result<String, String> {
    if old == new {
        return Ok(source.to_owned());
    }
    let mut offset = 0;
    for line in source.split_inclusive('\n') {
        let content = line.trim_end();
        if content.contains(key) && content.ends_with(old) {
            let end = offset + content.len();
            let mut candidate = source.to_owned();
            candidate.replace_range(end - old.len()..end, new);
            if let Ok(Document::Ini(check)) = Document::parse("ini", Some(&candidate))
                && check.get_from(Some(section), key) == Some(new)
            {
                return Ok(candidate);
            }
        }
        offset += line.len();
    }
    Err(format!("无法保留原文修改 INI 设置项「{section}.{key}」"))
}

// 只找原文插入位置。空节插在节标题后，节尾的注释和空行保持原位。
fn ini_insert_offset(source: &str, section: &str) -> Option<usize> {
    let mut offset = 0;
    let mut insert = None;
    for line in source.split_inclusive('\n') {
        offset += line.len();
        let line = line.trim_start_matches('\u{feff}').trim_start();
        if let Some(header) = line.strip_prefix('[') {
            if insert.is_some() {
                break;
            }
            if header
                .split_once(']')
                .is_some_and(|(name, _)| name.trim() == section)
            {
                insert = Some(offset);
            }
        } else if insert.is_some() && !line.starts_with([';', '#']) && line.contains(['=', ':']) {
            insert = Some(offset);
        }
    }
    insert
}

fn insert_ini(
    source: &str,
    doc: &Ini,
    section: &str,
    key: &str,
    raw: &str,
) -> Result<String, String> {
    let newline = if source.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let (offset, header) = if doc.section(Some(section)).is_some() {
        let end = ini_insert_offset(source, section)
            .ok_or_else(|| format!("无法定位 INI 节「{section}」"))?;
        (end, String::new())
    } else {
        (source.len(), format!("{newline}[{section}]{newline}"))
    };
    let (before, after) = source.split_at(offset);
    let mut result = before.to_owned();
    if !before.is_empty() && !before.ends_with('\n') {
        result.push_str(newline);
    }
    result.push_str(&header);
    result.push_str(&format!("{key}={raw}{newline}"));
    result.push_str(after);
    Ok(result)
}

pub(super) fn number(key: &str) -> bool {
    key.bytes().all(|b| b.is_ascii_digit())
}

impl Document {
    pub fn parse(format: &str, source: Option<&str>) -> Result<Self, String> {
        let raw = source.unwrap_or_default().trim_start_matches('\u{feff}');
        match format {
            "yaml" => Yaml::parse(source.unwrap_or_default()).map(Self::Yaml),
            "json" => serde_json::from_str(if source.is_some() { raw } else { "null" })
                .map(Self::Json)
                .map_err(|e| format!("JSON 格式错误：{e}")),
            "toml" => raw
                .parse()
                .map(Self::Toml)
                .map_err(|e: toml_edit::TomlError| format!("TOML 格式错误：{}", e.message())),
            "ini" => Ini::load_from_str_opt(
                raw,
                ini::ParseOption {
                    enabled_quote: false,
                    enabled_escape: false,
                    ..Default::default()
                },
            )
            .map(Self::Ini)
            .map_err(|e| format!("INI 格式错误：{e}")),
            _ => Err("未知配置格式".into()),
        }
    }

    pub fn get(&self, s: &Setting) -> Option<Value> {
        self.lookup(s).and_then(Result::ok)
    }

    fn raw_lookup(&self, s: &Setting) -> Option<Result<Value, &'static str>> {
        match self {
            Self::Yaml(doc) => doc.lookup(&s.key),
            Self::Json(doc) => {
                let mut v = doc;
                for k in s.key.split('.') {
                    v = if number(k) {
                        v.get(k.parse::<usize>().ok()?)?
                    } else {
                        v.get(k)?
                    };
                }
                Some(Ok(v.clone()))
            }
            Self::Toml(doc) => {
                let mut item = doc.as_item();
                for k in s.key.split('.') {
                    item = if number(k) {
                        item.get(k.parse::<usize>().ok()?)?
                    } else {
                        item.get(k)?
                    };
                }
                Some(match item.as_value() {
                    Some(Toml::String(v)) => Ok(v.value().clone().into()),
                    Some(Toml::Boolean(v)) => Ok((*v.value()).into()),
                    Some(Toml::Integer(v)) => Ok((*v.value()).into()),
                    // 非有限数字转成 JSON 会变成 null，不能误判为没设置。
                    Some(Toml::Float(v)) if !v.value().is_finite() => Err("数值越界"),
                    Some(Toml::Float(v)) => Ok((*v.value()).into()),
                    _ => Err("不是可读取的 TOML 标量"),
                })
            }
            Self::Ini(doc) => {
                let (section, key) = s.key.split_once('.')?;
                let raw = doc.get_from(Some(section), key)?;
                Some(match s.kind {
                    Kind::Bool => [true, false]
                        .into_iter()
                        .find(|b| s.bool_text(*b) == raw)
                        .map(Value::Bool)
                        .ok_or("无法按声明读取 INI 布尔值"),
                    Kind::Number => raw
                        .parse()
                        .map(Value::Number)
                        .map_err(|_| "无法读取 INI 数字"),
                    Kind::Select => Ok(s
                        .options
                        .iter()
                        .find(|o| text(&o.value) == raw)
                        .map(|o| o.value.clone())
                        .unwrap_or_else(|| raw.into())),
                    Kind::Text | Kind::Hotkey => Ok(raw.into()),
                })
            }
        }
    }

    /// 键缺失为 None，键存在但无法读成设置值时返回具体原因。
    pub(crate) fn lookup(&self, s: &Setting) -> Option<Result<Value, &'static str>> {
        let raw = self.raw_lookup(s)?;
        Some(match raw {
            Ok(value) if s.kind == Kind::Hotkey => {
                crate::hotkeys::decode_value(s, &value).map_err(|_| "快捷键原值读不出")
            }
            other => other,
        })
    }

    pub fn edit(self, s: &Setting, v: Value, source: Option<&str>) -> Result<String, String> {
        let missing = || format!("设置项「{}」的路径「{}」与配置结构不符", s.id, s.key);
        let (v, expected) = if s.kind == Kind::Hotkey {
            if matches!(self.lookup(s), Some(Err(_))) {
                return Err(format!("设置项「{}」原值读不出，不擅自改写", s.id));
            }
            let logical = crate::hotkeys::canonical_value(&v)?;
            let old = self.raw_lookup(s).and_then(Result::ok);
            let format = match &self {
                Self::Json(_) => "json",
                Self::Toml(_) => "toml",
                Self::Ini(_) => "ini",
                Self::Yaml(_) => "yaml",
            };
            let raw = crate::hotkeys::encode_value(old.as_ref(), s, &logical, format)?;
            (raw, Some(logical))
        } else {
            (v, None)
        };
        match self {
            Self::Yaml(doc) => doc.edit(s, v),
            Self::Json(mut doc) => {
                let mut item = &mut doc;
                for k in s.key.split('.') {
                    if number(k) {
                        let index = k.parse::<usize>().map_err(|_| missing())?;
                        if item.is_null() {
                            *item = Value::Array(vec![])
                        }
                        let array = item.as_array_mut().ok_or_else(missing)?;
                        if index == array.len() {
                            array.push(Value::Null)
                        }
                        item = array.get_mut(index).ok_or_else(missing)?;
                    } else {
                        if item.is_null() {
                            *item = Value::Object(Default::default())
                        }
                        item = item
                            .as_object_mut()
                            .ok_or_else(missing)?
                            .entry(k)
                            .or_insert(Value::Null);
                    }
                }
                if s.kind != Kind::Hotkey && (item.is_array() || item.is_object()) {
                    return Err(missing());
                }
                *item = v;
                serde_json::to_string_pretty(&doc).map_err(|e| format!("生成 JSON 失败：{e}"))
            }
            Self::Toml(mut doc) => {
                let mut value = match v {
                    Value::Bool(b) => Toml::from(b),
                    Value::String(t) => Toml::from(t),
                    Value::Number(n) if n.is_i64() => Toml::from(n.as_i64().unwrap()),
                    Value::Number(n) if n.is_f64() => Toml::from(n.as_f64().unwrap()),
                    _ => return Err("无法表示为 TOML 标量".into()),
                };
                let mut item = doc.as_item_mut();
                for k in s.key.split('.') {
                    if number(k) {
                        let index = k.parse::<usize>().map_err(|_| missing())?;
                        if item.is_none() {
                            *item = toml_edit::value(toml_edit::Array::new());
                        }
                        if let Some(a) = item.as_array_mut()
                            && index == a.len()
                        {
                            a.push(toml_edit::InlineTable::new());
                        }
                        item = item.get_mut(index).ok_or_else(missing)?;
                    } else {
                        item = item.get_mut(k).ok_or_else(missing)?;
                    }
                }
                if let Some(old) = item.as_value() {
                    if old.is_array() || old.as_inline_table().is_some_and(|t| !t.is_empty()) {
                        return Err(missing());
                    }
                    *value.decor_mut() = old.decor().clone();
                } else if !item.is_none() {
                    return Err(missing());
                }
                *item = Item::Value(value);
                Ok(doc.to_string())
            }
            Self::Ini(mut doc) => {
                let (section, key) = s.key.split_once('.').ok_or_else(missing)?;
                let raw = if s.kind == Kind::Bool {
                    s.bool_text(v == true).to_owned()
                } else {
                    text(&v)
                };
                if raw.contains(['\n', '\r']) || raw.trim() != raw {
                    return Err("INI 值不能包含换行或首尾空白".into());
                }
                let candidate = if let Some(source) = source {
                    if let Some(old) = doc.get_from(Some(section), key) {
                        return replace_ini(source, section, key, old, &raw);
                    }
                    insert_ini(source, &doc, section, key, &raw)?
                } else {
                    doc.with_section(Some(section)).set(key, raw);
                    let mut bytes = vec![];
                    doc.write_to_policy(&mut bytes, ini::EscapePolicy::Nothing)
                        .map_err(|e| format!("生成 INI 失败：{e}"))?;
                    String::from_utf8(bytes).map_err(|e| format!("INI 编码错误：{e}"))?
                };
                if Self::parse("ini", Some(&candidate))?.get(s).as_ref()
                    != Some(expected.as_ref().unwrap_or(&v))
                {
                    return Err(format!("INI 设置项「{}」回读值不一致", s.id));
                }
                Ok(candidate)
            }
        }
    }
}
