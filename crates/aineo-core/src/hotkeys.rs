//! 全局快捷键：按键组合标准化、三种配置写法转换、冲突汇总与改写。
pub mod owner;
mod system;
use crate::{
    home::Home,
    manifest::{HotkeyFormat, Kind, Setting},
    prefs,
    registry::{self, App, Result, ScanError, invalid},
    settings,
    toggle::Host,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::{fmt, str::FromStr};
use system::SystemProbe;

const LETTERS: [&str; 26] = [
    "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O", "P", "Q", "R", "S",
    "T", "U", "V", "W", "X", "Y", "Z",
];
const DIGITS: [&str; 10] = ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9"];
const FUNCTION_KEYS: [&str; 24] = [
    "F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12", "F13", "F14", "F15",
    "F16", "F17", "F18", "F19", "F20", "F21", "F22", "F23", "F24",
];
const NUMPAD_KEYS: [&str; 10] = [
    "Numpad0", "Numpad1", "Numpad2", "Numpad3", "Numpad4", "Numpad5", "Numpad6", "Numpad7",
    "Numpad8", "Numpad9",
];

struct NamedKey {
    name: &'static str,
    vk: u8,
    aliases: &'static [&'static str],
}

const NAMED_KEYS: &[NamedKey] = &[
    NamedKey {
        name: "Backspace",
        vk: 0x08,
        aliases: &["back", "bk"],
    },
    NamedKey {
        name: "Tab",
        vk: 0x09,
        aliases: &[],
    },
    NamedKey {
        name: "Enter",
        vk: 0x0D,
        aliases: &["return"],
    },
    NamedKey {
        name: "Pause",
        vk: 0x13,
        aliases: &["break"],
    },
    NamedKey {
        name: "CapsLock",
        vk: 0x14,
        aliases: &["caps"],
    },
    NamedKey {
        name: "Esc",
        vk: 0x1B,
        aliases: &["escape"],
    },
    NamedKey {
        name: "Space",
        vk: 0x20,
        aliases: &["spacebar"],
    },
    NamedKey {
        name: "PageUp",
        vk: 0x21,
        aliases: &["pgup"],
    },
    NamedKey {
        name: "PageDown",
        vk: 0x22,
        aliases: &["pgdn"],
    },
    NamedKey {
        name: "End",
        vk: 0x23,
        aliases: &[],
    },
    NamedKey {
        name: "Home",
        vk: 0x24,
        aliases: &[],
    },
    NamedKey {
        name: "Left",
        vk: 0x25,
        aliases: &["arrowleft"],
    },
    NamedKey {
        name: "Up",
        vk: 0x26,
        aliases: &["arrowup"],
    },
    NamedKey {
        name: "Right",
        vk: 0x27,
        aliases: &["arrowright"],
    },
    NamedKey {
        name: "Down",
        vk: 0x28,
        aliases: &["arrowdown"],
    },
    NamedKey {
        name: "PrintScreen",
        vk: 0x2C,
        aliases: &["prtsc", "prtscn", "print"],
    },
    NamedKey {
        name: "Insert",
        vk: 0x2D,
        aliases: &["ins"],
    },
    NamedKey {
        name: "Delete",
        vk: 0x2E,
        aliases: &["del"],
    },
    NamedKey {
        name: "Help",
        vk: 0x2F,
        aliases: &[],
    },
    NamedKey {
        name: "NumLock",
        vk: 0x90,
        aliases: &[],
    },
    NamedKey {
        name: "ScrollLock",
        vk: 0x91,
        aliases: &["scroll"],
    },
    NamedKey {
        name: "NumpadMultiply",
        vk: 0x6A,
        aliases: &["numpad*", "multiply"],
    },
    NamedKey {
        name: "NumpadAdd",
        vk: 0x6B,
        aliases: &["numpad+", "add"],
    },
    NamedKey {
        name: "NumpadSeparator",
        vk: 0x6C,
        aliases: &[],
    },
    NamedKey {
        name: "NumpadSubtract",
        vk: 0x6D,
        aliases: &["numpad-", "subtract"],
    },
    NamedKey {
        name: "NumpadDecimal",
        vk: 0x6E,
        aliases: &["numpad.", "decimal"],
    },
    NamedKey {
        name: "NumpadDivide",
        vk: 0x6F,
        aliases: &["numpad/", "divide"],
    },
    NamedKey {
        name: "Semicolon",
        vk: 0xBA,
        aliases: &[";"],
    },
    NamedKey {
        name: "Equal",
        vk: 0xBB,
        aliases: &["=", "plus", "+"],
    },
    NamedKey {
        name: "Comma",
        vk: 0xBC,
        aliases: &[","],
    },
    NamedKey {
        name: "Minus",
        vk: 0xBD,
        aliases: &["-"],
    },
    NamedKey {
        name: "Period",
        vk: 0xBE,
        aliases: &[".", "dot"],
    },
    NamedKey {
        name: "Slash",
        vk: 0xBF,
        aliases: &["/"],
    },
    NamedKey {
        name: "Backquote",
        vk: 0xC0,
        aliases: &["`", "tilde", "grave"],
    },
    NamedKey {
        name: "BracketLeft",
        vk: 0xDB,
        aliases: &["[", "openbracket", "lbracket"],
    },
    NamedKey {
        name: "Backslash",
        vk: 0xDC,
        aliases: &["\\"],
    },
    NamedKey {
        name: "BracketRight",
        vk: 0xDD,
        aliases: &["]", "closebracket", "rbracket"],
    },
    NamedKey {
        name: "Quote",
        vk: 0xDE,
        aliases: &["'"],
    },
    NamedKey {
        name: "VolumeMute",
        vk: 0xAD,
        aliases: &["mute", "volumemute"],
    },
    NamedKey {
        name: "VolumeDown",
        vk: 0xAE,
        aliases: &["voldown", "volumedown"],
    },
    NamedKey {
        name: "VolumeUp",
        vk: 0xAF,
        aliases: &["volup", "volumeup"],
    },
    NamedKey {
        name: "MediaNextTrack",
        vk: 0xB0,
        aliases: &["medianext", "nexttrack"],
    },
    NamedKey {
        name: "MediaPrevTrack",
        vk: 0xB1,
        aliases: &["mediaprev", "prevtrack", "previous"],
    },
    NamedKey {
        name: "MediaStop",
        vk: 0xB2,
        aliases: &["mediastop"],
    },
    NamedKey {
        name: "MediaPlayPause",
        vk: 0xB3,
        aliases: &["playpause"],
    },
    NamedKey {
        name: "LaunchMail",
        vk: 0xB4,
        aliases: &["launchmail"],
    },
    NamedKey {
        name: "LaunchMediaSelect",
        vk: 0xB5,
        aliases: &["mediaselect"],
    },
    NamedKey {
        name: "LaunchApp1",
        vk: 0xB6,
        aliases: &["launchapp1"],
    },
    NamedKey {
        name: "LaunchApp2",
        vk: 0xB7,
        aliases: &["launchapp2"],
    },
    NamedKey {
        name: "BrowserBack",
        vk: 0xA6,
        aliases: &[],
    },
    NamedKey {
        name: "BrowserForward",
        vk: 0xA7,
        aliases: &[],
    },
    NamedKey {
        name: "BrowserRefresh",
        vk: 0xA8,
        aliases: &["refresh"],
    },
    NamedKey {
        name: "BrowserStop",
        vk: 0xA9,
        aliases: &[],
    },
    NamedKey {
        name: "BrowserSearch",
        vk: 0xAA,
        aliases: &[],
    },
    NamedKey {
        name: "BrowserFavorites",
        vk: 0xAB,
        aliases: &["favorites"],
    },
    NamedKey {
        name: "BrowserHome",
        vk: 0xAC,
        aliases: &[],
    },
];

fn key_from_name(token: &str) -> Option<(u8, &'static str)> {
    let token = token.trim();
    if token.is_empty() {
        return None;
    }
    let lower = token.to_ascii_lowercase();
    if lower.len() == 1 {
        let b = lower.as_bytes()[0];
        if b.is_ascii_lowercase() {
            let index = usize::from(b - b'a');
            return Some((b.to_ascii_uppercase(), LETTERS[index]));
        }
        if b.is_ascii_digit() {
            let index = usize::from(b - b'0');
            return Some((b, DIGITS[index]));
        }
    }
    if let Some(rest) = lower.strip_prefix('d')
        && rest.len() == 1
        && let Some(b) = rest.bytes().next()
        && b.is_ascii_digit()
    {
        return Some((b, DIGITS[usize::from(b - b'0')]));
    }
    if let Some(rest) = lower.strip_prefix('f')
        && !rest.is_empty()
        && rest.bytes().all(|b| b.is_ascii_digit())
        && let Ok(number) = rest.parse::<usize>()
        && (1..=FUNCTION_KEYS.len()).contains(&number)
    {
        return Some((
            u8::try_from(0x70 + number - 1).ok()?,
            FUNCTION_KEYS[number - 1],
        ));
    }
    for prefix in ["numpad", "num", "kp"] {
        if let Some(rest) = lower.strip_prefix(prefix)
            && rest.len() == 1
            && let Some(b) = rest.bytes().next()
            && b.is_ascii_digit()
        {
            let index = usize::from(b - b'0');
            return Some((u8::try_from(0x60 + index).ok()?, NUMPAD_KEYS[index]));
        }
    }
    for key in NAMED_KEYS {
        if key.name.eq_ignore_ascii_case(token)
            || key
                .aliases
                .iter()
                .any(|alias| alias.eq_ignore_ascii_case(token))
        {
            return Some((key.vk, key.name));
        }
    }
    None
}

fn key_name(vk: u8) -> Option<&'static str> {
    match vk {
        0x41..=0x5A => Some(LETTERS[usize::from(vk - 0x41)]),
        0x30..=0x39 => Some(DIGITS[usize::from(vk - 0x30)]),
        0x70..=0x87 => Some(FUNCTION_KEYS[usize::from(vk - 0x70)]),
        0x60..=0x69 => Some(NUMPAD_KEYS[usize::from(vk - 0x60)]),
        _ => NAMED_KEYS
            .iter()
            .find(|key| key.vk == vk)
            .map(|key| key.name),
    }
}

fn split_parts(text: &str) -> Vec<&str> {
    if text == "+" {
        return vec!["+"];
    }
    if let Some(rest) = text.strip_suffix("++") {
        let mut parts: Vec<&str> = if rest.is_empty() {
            vec![]
        } else {
            rest.split('+').collect()
        };
        parts.push("+");
        return parts;
    }
    text.split('+').collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Combo {
    ctrl: bool,
    alt: bool,
    shift: bool,
    win: bool,
    vk: u8,
}

impl Combo {
    pub fn parse(text: &str) -> std::result::Result<Self, String> {
        let text = text.trim();
        if text.is_empty() {
            return Err("按键组合不能为空".into());
        }
        let mut ctrl = false;
        let mut alt = false;
        let mut shift = false;
        let mut win = false;
        let mut key = None;
        for part in split_parts(text) {
            let part = part.trim();
            if part.is_empty() {
                return Err(format!("按键组合「{text}」写法无效"));
            }
            match part.to_ascii_lowercase().as_str() {
                "ctrl" | "control" => ctrl = true,
                "alt" => alt = true,
                "shift" => shift = true,
                "win" | "windows" | "super" | "meta" => win = true,
                _ => {
                    let parsed =
                        key_from_name(part).ok_or_else(|| format!("无法识别按键「{part}」"))?;
                    if key.replace(parsed).is_some() {
                        return Err(format!("按键组合「{text}」只能包含一个普通键"));
                    }
                }
            }
        }
        let (vk, _) = key.ok_or_else(|| format!("按键组合「{text}」缺少普通键"))?;
        Ok(Self {
            ctrl,
            alt,
            shift,
            win,
            vk,
        })
    }

    pub fn ctrl(&self) -> bool {
        self.ctrl
    }

    pub fn alt(&self) -> bool {
        self.alt
    }

    pub fn shift(&self) -> bool {
        self.shift
    }

    pub fn win(&self) -> bool {
        self.win
    }

    pub fn vk(&self) -> u8 {
        self.vk
    }

    pub fn win32_modifiers(&self) -> u32 {
        let mut modifiers = 0;
        if self.alt {
            modifiers |= 0x0001;
        }
        if self.ctrl {
            modifiers |= 0x0002;
        }
        if self.shift {
            modifiers |= 0x0004;
        }
        if self.win {
            modifiers |= 0x0008;
        }
        modifiers
    }

    pub fn from_win32(modifiers: u32, vk: u8) -> Option<Self> {
        if modifiers & !0x000F != 0 || key_name(vk).is_none() {
            return None;
        }
        Some(Self {
            ctrl: modifiers & 0x0002 != 0,
            alt: modifiers & 0x0001 != 0,
            shift: modifiers & 0x0004 != 0,
            win: modifiers & 0x0008 != 0,
            vk,
        })
    }

    pub fn to_hotkeyf(&self) -> std::result::Result<u16, String> {
        if self.win {
            return Err("HOTKEYF 不支持 Win 键".into());
        }
        let mut modifiers = 0u8;
        if self.shift {
            modifiers |= 0x01;
        }
        if self.ctrl {
            modifiers |= 0x02;
        }
        if self.alt {
            modifiers |= 0x04;
        }
        Ok((u16::from(modifiers) << 8) | u16::from(self.vk))
    }

    pub fn from_hotkeyf(raw: u16) -> std::result::Result<Option<Self>, String> {
        if raw == 0 {
            return Ok(None);
        }
        let vk = (raw & 0xFF) as u8;
        let modifiers = (raw >> 8) as u8;
        if modifiers & !0x07 != 0 {
            return Err(format!("HOTKEYF 修饰键无法识别：{modifiers:#04x}"));
        }
        if key_name(vk).is_none() {
            return Err(format!("HOTKEYF 键码无法识别：{vk:#04x}"));
        }
        Ok(Some(Self {
            ctrl: modifiers & 0x02 != 0,
            alt: modifiers & 0x04 != 0,
            shift: modifiers & 0x01 != 0,
            win: false,
            vk,
        }))
    }
}

impl fmt::Display for Combo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.ctrl {
            f.write_str("Ctrl+")?;
        }
        if self.alt {
            f.write_str("Alt+")?;
        }
        if self.shift {
            f.write_str("Shift+")?;
        }
        if self.win {
            f.write_str("Win+")?;
        }
        f.write_str(key_name(self.vk).ok_or(fmt::Error)?)
    }
}

impl FromStr for Combo {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        Self::parse(s)
    }
}

impl Serialize for Combo {
    fn serialize<S: serde::Serializer>(
        &self,
        serializer: S,
    ) -> std::result::Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_string())
    }
}

impl<'de> Deserialize<'de> for Combo {
    fn deserialize<D: serde::Deserializer<'de>>(
        deserializer: D,
    ) -> std::result::Result<Self, D::Error> {
        let s = String::deserialize(deserializer)?;
        Self::parse(&s).map_err(serde::de::Error::custom)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    Managed,
    Fixed,
    External,
    System,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct External {
    pub combo: Combo,
    pub source: Source,
    pub candidates: Vec<String>,
    pub certain: bool,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Row {
    pub app_id: String,
    pub app_name: String,
    pub id: String,
    pub label: String,
    pub group: Option<String>,
    pub combo: Option<Combo>,
    pub source: Source,
    pub editable: bool,
    pub enabled: bool,
    pub owners: Vec<String>,
    pub conflict: bool,
    pub error: Option<String>,
    pub candidates: Vec<String>,
    pub certain: bool,
    /// 这个功能能否同时设多组快捷键。
    pub multiple: bool,
}

#[derive(Debug, Default, Serialize)]
pub struct Overview {
    pub rows: Vec<Row>,
    pub errors: Vec<ScanError>,
}

pub(crate) fn canonical_texts(
    value: &serde_json::Value,
) -> std::result::Result<Vec<String>, String> {
    let items = value
        .as_array()
        .ok_or_else(|| "应为快捷键文本数组".to_owned())?;
    let mut texts = Vec::with_capacity(items.len());
    for item in items {
        let text = item
            .as_str()
            .ok_or_else(|| "应为快捷键文本数组".to_owned())?;
        texts.push(Combo::parse(text)?.to_string());
    }
    Ok(texts)
}

pub(crate) fn canonical_value(
    value: &serde_json::Value,
) -> std::result::Result<serde_json::Value, String> {
    Ok(serde_json::Value::Array(
        canonical_texts(value)?
            .into_iter()
            .map(serde_json::Value::String)
            .collect(),
    ))
}

pub(crate) fn decode_value(
    s: &Setting,
    raw: &serde_json::Value,
) -> std::result::Result<serde_json::Value, String> {
    if raw.is_null() {
        return Ok(serde_json::Value::Null);
    }
    let combos: Vec<serde_json::Value> = match s.hotkey_format() {
        HotkeyFormat::Text => {
            let text = raw
                .as_str()
                .ok_or_else(|| "快捷键原值不是文本".to_owned())?;
            if text.trim().is_empty() {
                vec![]
            } else {
                vec![serde_json::Value::String(Combo::parse(text)?.to_string())]
            }
        }
        HotkeyFormat::PortableList => {
            let items = raw
                .as_array()
                .ok_or_else(|| "快捷键原值不是列表".to_owned())?;
            let mut found = Vec::with_capacity(items.len());
            for item in items {
                let portable = item
                    .as_object()
                    .and_then(|object| object.get("portable"))
                    .and_then(serde_json::Value::as_str)
                    .ok_or_else(|| "快捷键列表项缺少 portable".to_owned())?;
                found.push(serde_json::Value::String(
                    Combo::parse(portable)?.to_string(),
                ));
            }
            found
        }
        HotkeyFormat::Hotkeyf => {
            let raw_value = match raw {
                serde_json::Value::Number(number) => number
                    .as_u64()
                    .and_then(|value| u16::try_from(value).ok())
                    .ok_or_else(|| "HOTKEYF 数值越界".to_owned())?,
                serde_json::Value::String(text) => text
                    .trim()
                    .parse::<u16>()
                    .map_err(|_| "HOTKEYF 不是数字".to_owned())?,
                _ => return Err("HOTKEYF 原值类型无效".to_owned()),
            };
            match Combo::from_hotkeyf(raw_value)? {
                Some(combo) => vec![serde_json::Value::String(combo.to_string())],
                None => vec![],
            }
        }
    };
    Ok(serde_json::Value::Array(combos))
}

pub(crate) fn encode_value(
    old: Option<&serde_json::Value>,
    s: &Setting,
    value: &serde_json::Value,
    format: &str,
) -> std::result::Result<serde_json::Value, String> {
    let texts = canonical_texts(value)?;
    if s.hotkey_format() != HotkeyFormat::PortableList && texts.len() > 1 {
        return Err("最多一组按键组合".into());
    }
    match s.hotkey_format() {
        HotkeyFormat::Text => Ok(serde_json::Value::String(
            texts.into_iter().next().unwrap_or_default(),
        )),
        HotkeyFormat::Hotkeyf => {
            let Some(text) = texts.first() else {
                return Ok(serde_json::Value::Number(serde_json::Number::from(0)));
            };
            let raw = Combo::parse(text)?.to_hotkeyf()?;
            Ok(serde_json::Value::Number(serde_json::Number::from(raw)))
        }
        HotkeyFormat::PortableList => {
            if format != "json" {
                return Err("portable-list 只能用于 JSON 配置".into());
            }
            // 先按组合找回原来的列表项，剩下的才按顺序沿用，附加字段不会错给别的组合。
            let mut old_items: Vec<_> = old
                .and_then(serde_json::Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(serde_json::Value::as_object)
                .cloned()
                .map(Some)
                .collect();
            let mut kept: Vec<_> = texts
                .iter()
                .map(|text| {
                    old_items
                        .iter_mut()
                        .find(|item| {
                            item.as_ref()
                                .and_then(|map| map.get("portable")?.as_str())
                                .and_then(|old| Combo::parse(old).ok())
                                .is_some_and(|combo| combo.to_string() == *text)
                        })
                        .and_then(Option::take)
                })
                .collect();
            let mut rest = old_items.into_iter().flatten();
            let items = texts
                .into_iter()
                .zip(&mut kept)
                .map(|(text, item)| {
                    let mut map = item.take().or_else(|| rest.next()).unwrap_or_default();
                    map.insert("portable".into(), text.into());
                    serde_json::Value::Object(map)
                })
                .collect();
            Ok(serde_json::Value::Array(items))
        }
    }
}

fn array_combos(value: &serde_json::Value) -> std::result::Result<Vec<Combo>, String> {
    let items = value
        .as_array()
        .ok_or_else(|| "不是快捷键文本数组".to_owned())?;
    let mut combos = Vec::with_capacity(items.len());
    for item in items {
        let text = item
            .as_str()
            .ok_or_else(|| "不是快捷键文本数组".to_owned())?;
        combos.push(Combo::parse(text)?);
    }
    Ok(combos)
}

fn setting_combos(
    app: &App,
    s: &Setting,
) -> std::result::Result<std::result::Result<Vec<Combo>, String>, String> {
    let c = settings::config(app, &s.config).map_err(|e| e.to_string())?;
    let path = settings::config_path(app, c).map_err(|e| e.to_string())?;
    let text = settings::read(&path).map_err(|e| e.to_string())?;
    let lookup = match text {
        None => None,
        Some(text) => {
            let doc = settings::parse(&path, c, Some(&text)).map_err(|e| {
                format!(
                    "软件「{}」读取配置文件「{}」失败：{e}",
                    app.manifest.name,
                    path.display()
                )
            })?;
            doc.lookup(s)
        }
    };
    Ok(match lookup {
        Some(Err(_)) => Err(format!(
            "软件「{}」设置项「{}」原值读不出（{}）",
            app.manifest.name,
            s.id,
            path.display()
        )),
        Some(Ok(serde_json::Value::Null)) | None => match &s.default {
            Some(default) => array_combos(default).map_err(|e| e.to_string()),
            None => Ok(vec![]),
        },
        Some(Ok(value)) => array_combos(&value).map_err(|e| e.to_string()),
    })
}

fn enabled_by(app: &App, id: Option<&str>) -> std::result::Result<bool, String> {
    let Some(target) = id else {
        return Ok(true);
    };
    Ok(settings::boolean(app, target)
        .map_err(|e| format!("软件「{}」读取总开关状态失败：{e}", app.manifest.name))?
        .unwrap_or(false))
}

/// Windows 保留的组合：含 Win 键的全部、F12、Alt+Tab 系列、Alt+Esc、Alt+F4、
/// Alt+空格、Ctrl+Esc、Ctrl+Shift+Esc、Ctrl+Alt+Del。加了别的修饰键的（如 Shift+F12、
/// Ctrl+Alt+空格）软件可以正常注册，不算保留。
pub fn is_system_reserved(combo: Combo) -> bool {
    let held = (combo.ctrl(), combo.alt(), combo.shift());
    combo.win()
        || match combo.vk() {
            0x7B => held == (false, false, false),
            0x09 => combo.alt(),
            0x1B => combo.alt() != combo.ctrl(),
            0x73 | 0x20 => held == (false, true, false),
            0x2E => held == (true, true, false),
            _ => false,
        }
}

/// 探测占用的组合全集：aineo 支持的所有非 Windows 保留组合。
pub(crate) fn scan_combos() -> Vec<Combo> {
    let mut vks = BTreeSet::new();
    vks.extend(0x41u8..=0x5A);
    vks.extend(0x30u8..=0x39);
    vks.extend(0x70u8..=0x87);
    vks.extend(0x60u8..=0x69);
    for key in NAMED_KEYS {
        vks.insert(key.vk);
    }
    let mut combos = Vec::new();
    for modifiers in 0..=0x0007u32 {
        for &vk in &vks {
            if let Some(combo) = Combo::from_win32(modifiers, vk)
                && !is_system_reserved(combo)
            {
                combos.push(combo);
            }
        }
    }
    combos
}

pub(crate) trait Probe {
    fn occupied(&self, combos: &[Combo]) -> std::result::Result<BTreeSet<Combo>, String>;
    fn processes(&self) -> std::result::Result<Vec<owner::Process>, String>;
}

pub fn resolve_conflicts(mut rows: Vec<Row>, external: &[External]) -> Vec<Row> {
    rows.extend(external.iter().map(|item| Row {
        app_id: String::new(),
        app_name: String::new(),
        id: String::new(),
        label: item.label.clone(),
        group: None,
        combo: Some(item.combo),
        source: item.source,
        editable: false,
        enabled: true,
        owners: vec![],
        conflict: false,
        error: None,
        candidates: item.candidates.clone(),
        certain: item.certain,
        multiple: false,
    }));
    let mut groups: HashMap<Combo, (Vec<String>, usize)> = HashMap::new();
    for row in &rows {
        if row.enabled
            && let Some(combo) = row.combo
        {
            let entry = groups.entry(combo).or_default();
            entry.1 += 1;
            match row.source {
                Source::Managed | Source::Fixed => {
                    if !row.app_name.is_empty() {
                        entry.0.push(row.app_name.clone());
                    }
                }
                Source::External => {
                    for name in &row.candidates {
                        if !name.is_empty() && !entry.0.contains(name) {
                            entry.0.push(name.clone());
                        }
                    }
                }
                Source::System => {
                    if !row.label.is_empty() && !entry.0.contains(&row.label) {
                        entry.0.push(row.label.clone());
                    }
                }
            }
        }
    }
    for row in &mut rows {
        if let Some(combo) = row.combo
            && let Some((names, count)) = groups.get(&combo)
        {
            row.owners = names.clone();
            row.conflict = row.enabled && *count >= 2;
        } else {
            row.owners.clear();
            row.conflict = false;
        }
    }
    // 冲突在前，相同组合相邻；其余保持软件和声明顺序。
    rows.sort_by_key(|row| (!row.conflict, row.combo.filter(|_| row.conflict)));
    rows
}

fn build_rows(app: &App) -> std::result::Result<Vec<Row>, String> {
    let mut app_rows = Vec::new();
    for s in app
        .manifest
        .setting
        .iter()
        .filter(|s| s.kind == Kind::Hotkey)
    {
        let enabled = enabled_by(app, s.enabled_by.as_deref())?;
        let multiple = s.hotkey_format() == HotkeyFormat::PortableList;
        let result = setting_combos(app, s)?;
        match result {
            Err(reason) => app_rows.push(Row {
                app_id: app.manifest.id.clone(),
                app_name: app.manifest.name.clone(),
                id: s.id.clone(),
                label: s.label.clone(),
                group: s.group.clone(),
                combo: None,
                source: Source::Managed,
                editable: false,
                enabled,
                owners: vec![],
                conflict: false,
                error: Some(reason),
                candidates: vec![],
                certain: false,
                multiple,
            }),
            Ok(combos) if combos.is_empty() => app_rows.push(Row {
                app_id: app.manifest.id.clone(),
                app_name: app.manifest.name.clone(),
                id: s.id.clone(),
                label: s.label.clone(),
                group: s.group.clone(),
                combo: None,
                source: Source::Managed,
                editable: true,
                enabled,
                owners: vec![],
                conflict: false,
                error: None,
                candidates: vec![],
                certain: false,
                multiple,
            }),
            Ok(combos) => {
                for combo in combos {
                    app_rows.push(Row {
                        app_id: app.manifest.id.clone(),
                        app_name: app.manifest.name.clone(),
                        id: s.id.clone(),
                        label: s.label.clone(),
                        group: s.group.clone(),
                        combo: Some(combo),
                        source: Source::Managed,
                        editable: true,
                        enabled,
                        owners: vec![],
                        conflict: false,
                        error: None,
                        candidates: vec![],
                        certain: false,
                        multiple,
                    });
                }
            }
        }
    }
    for h in &app.manifest.hotkey {
        let enabled = enabled_by(app, h.enabled_by.as_deref())?;
        let combo = Combo::parse(&h.keys).map_err(|reason| {
            format!(
                "软件「{}」固定快捷键「{}」按键写法无效：{reason}",
                app.manifest.name, h.id
            )
        })?;
        app_rows.push(Row {
            app_id: app.manifest.id.clone(),
            app_name: app.manifest.name.clone(),
            id: h.id.clone(),
            label: h.label.clone(),
            group: h.group.clone(),
            combo: Some(combo),
            source: Source::Fixed,
            editable: false,
            enabled,
            owners: vec![],
            conflict: false,
            error: None,
            candidates: vec![],
            certain: false,
            multiple: false,
        });
    }
    Ok(app_rows)
}

pub fn overview(home: &Home, host: &dyn Host) -> Overview {
    overview_with(home, host, &SystemProbe)
}

/// 桌面启动后启动后台线程：每 2 秒看进程表，有软件启停时及之后 10 秒内扫描，
/// 平时每 30 秒扫一次。出错记日志，不弹窗，不退出线程。
pub fn watch(home: Home) {
    system::watch(home);
}

pub(crate) fn overview_with(home: &Home, host: &dyn Host, probe: &dyn Probe) -> Overview {
    let scan = registry::scan(home);
    let mut errors = scan.errors;
    let mut rows = Vec::new();
    let mut running: HashMap<String, bool> = HashMap::new();
    let mut running_programs: Vec<(String, String)> = Vec::new();
    for app in scan.apps {
        let id = app.manifest.id.clone();
        match build_rows(&app) {
            Ok(app_rows) => {
                let is_running = match crate::launch::try_status_with_host(home, host, &id) {
                    Ok(state) => state.is_running(),
                    Err(error) => {
                        errors.push(ScanError {
                            folder: id.clone(),
                            reason: format!(
                                "软件「{}」无法判断是否在运行：{error}",
                                app.manifest.name
                            ),
                        });
                        false
                    }
                };
                running.insert(id, is_running);
                if is_running {
                    match crate::launch::entry_path(&app) {
                        Ok(path) => running_programs.push((
                            owner::program_key(&path.to_string_lossy()),
                            app.manifest.name.clone(),
                        )),
                        Err(error) => {
                            eprintln!("无法读取软件「{}」的入口路径：{error}", app.manifest.name)
                        }
                    }
                }
                rows.extend(app_rows);
            }
            Err(reason) => errors.push(ScanError { folder: id, reason }),
        }
    }

    let saved = owner::load(home);
    let mut occupied = match probe.occupied(&scan_combos()) {
        Ok(occupied) => occupied,
        Err(error) => {
            let reason = format!("探测全局快捷键占用失败：{error}");
            eprintln!("{reason}");
            errors.push(ScanError {
                folder: "全局快捷键".into(),
                reason,
            });
            BTreeSet::new()
        }
    };
    occupied.retain(|combo| !is_system_reserved(*combo));
    let remembered = if saved.is_empty() {
        BTreeMap::new()
    } else {
        let processes = match probe.processes() {
            Ok(processes) => processes,
            Err(error) => {
                let reason = format!("无法读取进程表以核对快捷键占用者：{error}");
                eprintln!("{reason}");
                errors.push(ScanError {
                    folder: "全局快捷键".into(),
                    reason,
                });
                Vec::new()
            }
        };
        owner::adopt(&saved, &occupied, &processes)
    };

    let mut held = BTreeSet::new();
    for row in &rows {
        if row.enabled
            && matches!(row.source, Source::Managed | Source::Fixed)
            && row.combo.is_some_and(|combo| !is_system_reserved(combo))
            && running.get(&row.app_id).copied().unwrap_or(false)
            && let Some(combo) = row.combo
        {
            held.insert(combo);
        }
    }
    let mut external = Vec::new();
    for &combo in &occupied {
        if held.contains(&combo) {
            continue;
        }
        let (candidates, certain) = match remembered.get(&combo) {
            Some(owner) => {
                let mut names = Vec::new();
                for program in &owner.candidates {
                    let key = owner::program_key(program);
                    let name = running_programs
                        .iter()
                        .find(|(entry, _)| entry == &key)
                        .map(|(_, name)| name.clone())
                        .unwrap_or_else(|| owner::program_name(program));
                    if !name.is_empty() && !names.contains(&name) {
                        names.push(name);
                    }
                }
                let certain = owner.certain && !names.is_empty();
                (names, certain)
            }
            None => (Vec::new(), false),
        };
        external.push(External {
            combo,
            source: Source::External,
            candidates,
            certain,
            label: String::new(),
        });
    }
    errors.sort_by(|a, b| a.folder.cmp(&b.folder));
    Overview {
        rows: resolve_conflicts(rows, &external),
        errors,
    }
}

pub fn check(
    home: &Home,
    host: &dyn Host,
    id: &str,
    key: &str,
    combos: &[Combo],
) -> Result<Vec<Row>> {
    check_with(home, host, &SystemProbe, id, key, combos)
}

pub(crate) fn check_with(
    home: &Home,
    host: &dyn Host,
    probe: &dyn Probe,
    id: &str,
    key: &str,
    combos: &[Combo],
) -> Result<Vec<Row>> {
    let view = overview_with(home, host, probe);
    let mut rows: Vec<Row> = view
        .rows
        .into_iter()
        .filter(|row| {
            row.enabled
                && !(row.app_id == id && row.id == key)
                && row.combo.is_some_and(|combo| combos.contains(&combo))
        })
        .collect();
    for &combo in combos {
        if is_system_reserved(combo)
            && !rows
                .iter()
                .any(|row| row.source == Source::System && row.combo == Some(combo))
        {
            rows.push(Row {
                app_id: String::new(),
                app_name: String::new(),
                id: String::new(),
                label: "Windows 保留".into(),
                group: None,
                combo: Some(combo),
                source: Source::System,
                editable: false,
                enabled: true,
                owners: vec!["Windows 保留".into()],
                conflict: false,
                error: None,
                candidates: vec![],
                certain: false,
                multiple: false,
            });
        }
    }
    Ok(rows)
}

pub fn assign(
    home: &Home,
    host: &dyn Host,
    id: &str,
    key: &str,
    combos: &[Combo],
    clear: &[Combo],
) -> Result<Vec<String>> {
    assign_with(home, host, &SystemProbe, id, key, combos, clear)
}

pub(crate) fn assign_with(
    home: &Home,
    host: &dyn Host,
    probe: &dyn Probe,
    id: &str,
    key: &str,
    combos: &[Combo],
    clear: &[Combo],
) -> Result<Vec<String>> {
    let app = registry::info(home, id)?;
    let s = app
        .manifest
        .setting
        .iter()
        .find(|s| s.id == key)
        .ok_or_else(|| {
            let reason = if app.manifest.hotkey.iter().any(|h| h.id == key) {
                format!("软件「{}」的固定快捷键「{key}」不能修改", app.manifest.name)
            } else {
                format!("软件「{}」没有设置项「{key}」", app.manifest.name)
            };
            invalid(&app.dir, reason)
        })?;
    if s.kind != Kind::Hotkey {
        return Err(invalid(
            &app.dir,
            format!("软件「{}」设置项「{key}」不是快捷键", app.manifest.name),
        ));
    }
    let target_value = serde_json::Value::Array(
        combos
            .iter()
            .map(|combo| serde_json::Value::String(combo.to_string()))
            .collect(),
    );
    if let Some(reason) = settings::problem(s, &target_value) {
        return Err(invalid(
            &app.dir,
            format!("软件「{}」设置项「{key}」{reason}", app.manifest.name),
        ));
    }
    let view = overview_with(home, host, probe);
    for target in clear {
        for row in &view.rows {
            if row.combo == Some(*target)
                && matches!(
                    row.source,
                    Source::Fixed | Source::External | Source::System
                )
            {
                let kind = match row.source {
                    Source::Fixed => "固定快捷键",
                    Source::External => "外部占用",
                    Source::System => "系统占用",
                    Source::Managed => unreachable!(),
                };
                return Err(invalid(
                    &home.apps_dir().join(&row.app_id),
                    format!(
                        "软件「{}」的{kind}「{}」不能被清空",
                        row.app_name, row.label
                    ),
                ));
            }
        }
    }
    let mut affected: Vec<(String, String)> = Vec::new();
    for row in &view.rows {
        if row.source == Source::Managed
            && row.enabled
            && row.combo.is_some_and(|combo| clear.contains(&combo))
            && !(row.app_id == id && row.id == key)
        {
            let pair = (row.app_id.clone(), row.id.clone());
            if !affected.contains(&pair) {
                affected.push(pair);
            }
        }
    }
    let mut snapshots: BTreeMap<std::path::PathBuf, Option<String>> = BTreeMap::new();
    let mut restart = Vec::new();
    let result = (|| -> Result<()> {
        for (other_id, setting_id) in &affected {
            let other = registry::info(home, other_id)?;
            let other_setting = other
                .manifest
                .setting
                .iter()
                .find(|s| &s.id == setting_id)
                .ok_or_else(|| {
                    invalid(
                        &other.dir,
                        format!("软件「{}」没有设置项「{setting_id}」", other.manifest.name),
                    )
                })?;
            let c = settings::config(&other, &other_setting.config)?;
            let path = settings::config_path(&other, c)?;
            if !snapshots.contains_key(&path) {
                snapshots.insert(path.clone(), settings::read(&path)?);
            }
            let current = setting_combos(&other, other_setting)
                .map_err(|reason| {
                    invalid(
                        &path,
                        format!(
                            "软件「{}」设置项「{setting_id}」原值读不出：{reason}",
                            other.manifest.name
                        ),
                    )
                })?
                .map_err(|reason| invalid(&path, reason))?;
            let remaining: Vec<serde_json::Value> = current
                .into_iter()
                .filter(|combo| !clear.contains(combo))
                .map(|combo| serde_json::Value::String(combo.to_string()))
                .collect();
            let outcome = settings::set_with_host(
                home,
                host,
                other_id,
                setting_id,
                serde_json::Value::Array(remaining),
            )?;
            if outcome.needs_restart && !restart.iter().any(|item| item == other_id) {
                restart.push(other_id.clone());
            }
        }
        let outcome = settings::set_with_host(home, host, id, key, target_value)?;
        if outcome.needs_restart && !restart.iter().any(|item| item == id) {
            restart.push(id.to_owned());
        }
        Ok(())
    })();
    if let Err(error) = result {
        let mut failures = Vec::new();
        for (path, old) in snapshots.into_iter().rev() {
            let restored = match old {
                Some(text) => prefs::atomic_write(&path, &text),
                None => std::fs::remove_file(&path).map_err(registry::io_error(&path)),
            };
            if let Err(e) = restored {
                failures.push(format!("{}：{e}", path.display()));
            }
        }
        if !failures.is_empty() {
            return Err(invalid(
                &home.apps_dir().join(id),
                format!(
                    "软件「{id}」修改快捷键失败：{error}；恢复已清空的快捷键失败：{}",
                    failures.join("；")
                ),
            ));
        }
        return Err(error);
    }
    Ok(restart)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        activity,
        fixtures::{BASE, app},
        home::Home,
        manifest::Manifest,
        settings,
        toggle::tests::Fake,
    };
    use serde_json::{Value, json};
    use std::collections::{BTreeMap, BTreeSet};
    use std::fs;

    const THREE_FORMATS: &str = r#"
[[config]]
id="data"
path="config/data.json"
[[config]]
id="ini"
path="config/ui.ini"
[[setting]]
id="as-text"
label="文本快捷键"
type="hotkey"
config="ini"
key="hotkeys.capture"
[[setting]]
id="as-list"
label="列表快捷键"
type="hotkey"
hotkey_format="portable-list"
config="data"
key="capture"
[[setting]]
id="as-num"
label="数字快捷键"
type="hotkey"
hotkey_format="hotkeyf"
config="data"
key="hotkeyf"
"#;

    fn write_app(home: &Home, id: &str, name: &str, extra: &str) -> std::path::PathBuf {
        let dir = home.apps_dir().join(id);
        fs::create_dir_all(dir.join("app")).unwrap();
        fs::create_dir_all(dir.join("config")).unwrap();
        let header = BASE
            .replace("id=\"demo\"", &format!("id=\"{id}\""))
            .replace("name=\"样例\"", &format!("name=\"{name}\""));
        fs::write(dir.join("aineo.toml"), format!("{header}{extra}")).unwrap();
        dir
    }

    struct NoProbe;
    impl Probe for NoProbe {
        fn occupied(&self, _: &[Combo]) -> std::result::Result<BTreeSet<Combo>, String> {
            Ok(BTreeSet::new())
        }
        fn processes(&self) -> std::result::Result<Vec<owner::Process>, String> {
            Ok(Vec::new())
        }
    }

    struct FakeProbe {
        occupied: BTreeSet<Combo>,
        processes: Vec<owner::Process>,
    }
    impl FakeProbe {
        fn new(occupied: &[Combo], processes: Vec<owner::Process>) -> Self {
            Self {
                occupied: occupied.iter().copied().collect(),
                processes,
            }
        }
    }
    impl Probe for FakeProbe {
        fn occupied(&self, combos: &[Combo]) -> std::result::Result<BTreeSet<Combo>, String> {
            Ok(combos
                .iter()
                .copied()
                .filter(|combo| self.occupied.contains(combo))
                .collect())
        }
        fn processes(&self) -> std::result::Result<Vec<owner::Process>, String> {
            Ok(self.processes.clone())
        }
    }

    #[test]
    fn 三种写法读成标准文本() {
        // 场景：三种写法的配置文件各有按键组合与空值，读取设置视图时统一得到标准文本数组，空值为空数组
        let (_tmp, h, dir) = app(THREE_FORMATS);
        let values = || {
            let view = settings::describe(&h, "demo").unwrap();
            vec![
                view.configs[1].settings[0].value.clone(),
                view.configs[0].settings[0].value.clone(),
                view.configs[0].settings[1].value.clone(),
            ]
        };
        assert_eq!(values(), vec![json!([]), json!([]), json!([])]);

        fs::write(
            dir.join("config/ui.ini"),
            "[hotkeys]\ncapture=alt+control+k\n",
        )
        .unwrap();
        fs::write(
            dir.join("config/data.json"),
            r#"{"capture":[{"portable":"Alt+Control+k"},{"portable":"f9"}],"hotkeyf":1611}"#,
        )
        .unwrap();
        assert_eq!(
            values(),
            vec![
                json!(["Ctrl+Alt+K"]),
                json!(["Ctrl+Alt+K", "F9"]),
                json!(["Ctrl+Alt+K"]),
            ]
        );

        fs::write(dir.join("config/ui.ini"), "[hotkeys]\ncapture=\n").unwrap();
        fs::write(
            dir.join("config/data.json"),
            r#"{"capture":[],"hotkeyf":0}"#,
        )
        .unwrap();
        assert_eq!(values(), vec![json!([]), json!([]), json!([])]);
    }

    #[test]
    fn 改写保留原写法() {
        // 场景：通过统一数组接口修改三种写法的快捷键并清空，文件保持原有写法，JSON 列表项中的其他字段原样保留
        let (_tmp, h, dir) = app(THREE_FORMATS);
        fs::write(
            dir.join("config/ui.ini"),
            "; 快捷键配置\n[hotkeys]\ncapture=F3\n",
        )
        .unwrap();
        fs::write(
            dir.join("config/data.json"),
            r#"{"capture":[{"portable":"F3","global":true,"mode":2}],"hotkeyf":114}"#,
        )
        .unwrap();

        settings::set(&h, "demo", "as-text", json!(["shift+f2"])).unwrap();
        settings::set(&h, "demo", "as-list", json!(["alt+control+k"])).unwrap();
        settings::set(&h, "demo", "as-num", json!(["ctrl+shift+a"])).unwrap();

        assert_eq!(
            fs::read_to_string(dir.join("config/ui.ini")).unwrap(),
            "; 快捷键配置\n[hotkeys]\ncapture=Shift+F2\n"
        );
        let saved: Value =
            serde_json::from_str(&fs::read_to_string(dir.join("config/data.json")).unwrap())
                .unwrap();
        assert_eq!(
            saved,
            json!({
                "capture": [{"portable": "Ctrl+Alt+K", "global": true, "mode": 2}],
                "hotkeyf": 833
            })
        );

        settings::set(&h, "demo", "as-text", json!([])).unwrap();
        settings::set(&h, "demo", "as-list", json!([])).unwrap();
        settings::set(&h, "demo", "as-num", json!([])).unwrap();

        assert_eq!(
            fs::read_to_string(dir.join("config/ui.ini")).unwrap(),
            "; 快捷键配置\n[hotkeys]\ncapture=\n"
        );
        let cleared: Value =
            serde_json::from_str(&fs::read_to_string(dir.join("config/data.json")).unwrap())
                .unwrap();
        assert_eq!(cleared, json!({"capture": [], "hotkeyf": 0}));
    }

    #[test]
    fn 不同写法视为同一组合() {
        // 场景：大小写、常见别名和修饰键顺序不同的组合解析结果相等，输出标准顺序并给出正确的 Win32 修饰值与虚拟键码
        let k1 = Combo::parse("alt+control+k").unwrap();
        let k2 = Combo::parse("CTRL+ALT+k").unwrap();
        let k3 = Combo::parse("Control + Alt + K").unwrap();
        assert_eq!(k1, k2);
        assert_eq!(k2, k3);
        assert_eq!(k1.to_string(), "Ctrl+Alt+K");
        assert_eq!(k1.win32_modifiers(), 0x0001 | 0x0002);
        assert_eq!(k1.vk(), 0x4B);
        assert_eq!(k1.to_hotkeyf(), Ok(0x064B));
        assert_eq!(Combo::from_hotkeyf(0x064B), Ok(Some(k1)));
        assert_eq!(Combo::from_win32(0x0003, 0x4B), Some(k1));

        let esc1 = Combo::parse("win+shift+escape").unwrap();
        let esc2 = Combo::parse("Shift+Super+Esc").unwrap();
        assert_eq!(esc1, esc2);
        assert_eq!(esc1.to_string(), "Shift+Win+Esc");
        assert_eq!(esc1.win32_modifiers(), 0x0004 | 0x0008);
        assert_eq!(esc1.vk(), 0x1B);
        assert!(esc1.to_hotkeyf().is_err());

        let full = Combo::parse("win+shift+alt+control+f24").unwrap();
        assert_eq!(full.to_string(), "Ctrl+Alt+Shift+Win+F24");
        assert_eq!(full.vk(), 0x87);

        for (a, b, canonical) in [
            ("Ctrl+D5", "Control+5", "Ctrl+5"),
            ("Alt+ArrowUp", "alt+up", "Alt+Up"),
            ("Ctrl+Del", "Control+Delete", "Ctrl+Delete"),
            ("Shift+PgDn", "shift+pagedown", "Shift+PageDown"),
            ("Num0", "numpad0", "Numpad0"),
            ("Ctrl+,", "Ctrl+Comma", "Ctrl+Comma"),
            ("PrtSc", "printscreen", "PrintScreen"),
            ("PlayPause", "MediaPlayPause", "MediaPlayPause"),
        ] {
            let left = Combo::parse(a).unwrap();
            let right = Combo::parse(b).unwrap();
            assert_eq!(left, right, "{a} vs {b}");
            assert_eq!(left.to_string(), canonical);
        }
    }

    #[test]
    fn 清单写错时指出哪一项() {
        // 场景：固定快捷键写法无效、enabled_by 指向不存在或非布尔项、非快捷键设置使用专属字段时，报错指明具体项 ID
        let base = format!(
            "{BASE}\n[[config]]\nid='data'\npath='config/data.json'\n[[config]]\nid='ini'\npath='config/ui.ini'\n[[setting]]\nid='title'\nlabel='标题'\nconfig='data'\nkey='title'\ntype='text'\n"
        );
        for (item_id, snippet) in [
            (
                "bad-fixed",
                "[[hotkey]]\nid='bad-fixed'\nlabel='固定'\nkeys='Ctrl+NotAKey'\n",
            ),
            (
                "empty-fixed",
                "[[hotkey]]\nid='empty-fixed'\nlabel='空固定'\nkeys=' '\n",
            ),
            (
                "bad-default",
                "[[setting]]\nid='bad-default'\nlabel='默认错'\nconfig='data'\nkey='k'\ntype='hotkey'\ndefault=['Ctrl+']\n",
            ),
            (
                "missing-toggle",
                "[[setting]]\nid='missing-toggle'\nlabel='缺开关'\nconfig='data'\nkey='k'\ntype='hotkey'\nenabled_by='ghost'\n",
            ),
            (
                "nonbool-toggle",
                "[[setting]]\nid='nonbool-toggle'\nlabel='非布尔'\nconfig='data'\nkey='k'\ntype='hotkey'\nenabled_by='title'\n",
            ),
            (
                "wrong-format-kind",
                "[[setting]]\nid='wrong-format-kind'\nlabel='错用格式'\nconfig='data'\nkey='k'\ntype='text'\nhotkey_format='text'\n",
            ),
            (
                "wrong-enabled-kind",
                "[[setting]]\nid='wrong-enabled-kind'\nlabel='错用开关'\nconfig='data'\nkey='k'\ntype='number'\nenabled_by='title'\n",
            ),
            (
                "ini-portable",
                "[[setting]]\nid='ini-portable'\nlabel='INI列表'\nconfig='ini'\nkey='a.b'\ntype='hotkey'\nhotkey_format='portable-list'\n",
            ),
        ] {
            let err = Manifest::parse(&format!("{base}{snippet}"), "demo").unwrap_err();
            assert!(err.contains(item_id), "期望错误包含 {item_id}，实际：{err}");
        }
    }

    #[test]
    fn 两个软件相同组合标冲突() {
        // 场景：两个软件各自启用了相同的按键组合，总表将冲突项排在前面并全部标为冲突，改前检查不含自身这一项
        let tmp = tempfile::tempdir().unwrap();
        let home = Home::new(tmp.path());
        let host = Fake::new(false, false);

        let d1 = write_app(
            &home,
            "alpha",
            "甲软件",
            r#"
[[config]]
id="c"
path="config/c.json"
[[setting]]
id="capture"
label="截图"
type="hotkey"
config="c"
key="capture"
"#,
        );
        fs::write(d1.join("config/c.json"), r#"{"capture":"Ctrl+Alt+K"}"#).unwrap();

        let d2 = write_app(
            &home,
            "beta",
            "乙软件",
            r#"
[[config]]
id="c"
path="config/c.json"
[[setting]]
id="shot"
label="快拍"
type="hotkey"
hotkey_format="portable-list"
config="c"
key="shot"
"#,
        );
        fs::write(
            d2.join("config/c.json"),
            r#"{"shot":[{"portable":"F9"},{"portable":"alt+control+k"}]}"#,
        )
        .unwrap();

        let view = overview_with(&home, &host, &NoProbe);
        assert!(view.errors.is_empty());
        assert_eq!(view.rows.len(), 3);
        let target = Combo::parse("Ctrl+Alt+K").unwrap();
        assert_eq!(view.rows[0].combo, Some(target));
        assert_eq!(view.rows[1].combo, Some(target));
        assert!(view.rows[0].conflict && view.rows[1].conflict);
        assert_eq!(view.rows[0].owners, vec!["甲软件", "乙软件"]);
        assert_eq!(view.rows[1].owners, vec!["甲软件", "乙软件"]);
        assert!(!view.rows[2].conflict);
        assert_eq!(view.rows[2].combo, Some(Combo::parse("F9").unwrap()));

        let hits = check_with(&home, &host, &NoProbe, "alpha", "capture", &[target]).unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].app_id, "beta");
        assert_eq!(hits[0].id, "shot");
    }

    #[test]
    fn 没启用的不算冲突() {
        // 场景：两个软件设了同一组合，但其中一个由布尔设置项总开关关闭，总表标为未启用且双方都不算冲突
        let tmp = tempfile::tempdir().unwrap();
        let home = Home::new(tmp.path());
        let host = Fake::new(false, false);

        let d1 = write_app(
            &home,
            "alpha",
            "甲软件",
            r#"
[[config]]
id="c"
path="config/c.json"
[[setting]]
id="master"
label="启用快捷键"
type="bool"
config="c"
key="master"
[[setting]]
id="capture"
label="截图"
type="hotkey"
enabled_by="master"
config="c"
key="capture"
"#,
        );
        fs::write(
            d1.join("config/c.json"),
            r#"{"master":false,"capture":"Ctrl+Alt+K"}"#,
        )
        .unwrap();

        let d2 = write_app(
            &home,
            "beta",
            "乙软件",
            r#"
[[config]]
id="c"
path="config/c.json"
[[setting]]
id="shot"
label="快拍"
type="hotkey"
config="c"
key="shot"
"#,
        );
        fs::write(d2.join("config/c.json"), r#"{"shot":"Ctrl+Alt+K"}"#).unwrap();

        let view = overview_with(&home, &host, &NoProbe);
        assert_eq!(view.rows.len(), 2);
        let alpha = view.rows.iter().find(|r| r.app_id == "alpha").unwrap();
        let beta = view.rows.iter().find(|r| r.app_id == "beta").unwrap();
        assert!(!alpha.enabled && !alpha.conflict);
        assert!(beta.enabled && !beta.conflict);
        assert_eq!(beta.owners, vec!["乙软件"]);

        let target = Combo::parse("Ctrl+Alt+K").unwrap();
        assert!(
            check_with(&home, &host, &NoProbe, "beta", "shot", &[target])
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn 固定快捷键参与冲突() {
        // 场景：软件声明的固定快捷键列在总表中且不可修改，与其他项相同组合时双方均标冲突且不能被清空
        let tmp = tempfile::tempdir().unwrap();
        let home = Home::new(tmp.path());
        let host = Fake::new(false, false);

        write_app(
            &home,
            "alpha",
            "甲软件",
            r#"
[[hotkey]]
id="pin"
label="窗口置顶"
group="窗口"
keys="Ctrl+Shift+T"
"#,
        );
        let d2 = write_app(
            &home,
            "beta",
            "乙软件",
            r#"
[[config]]
id="c"
path="config/c.json"
[[setting]]
id="top"
label="置顶"
type="hotkey"
config="c"
key="top"
"#,
        );
        fs::write(d2.join("config/c.json"), r#"{"top":"ctrl+shift+t"}"#).unwrap();

        let view = overview_with(&home, &host, &NoProbe);
        assert_eq!(view.rows.len(), 2);
        let fixed = view.rows.iter().find(|r| r.app_id == "alpha").unwrap();
        let managed = view.rows.iter().find(|r| r.app_id == "beta").unwrap();
        assert_eq!(fixed.source, Source::Fixed);
        assert!(!fixed.editable);
        assert_eq!(fixed.group.as_deref(), Some("窗口"));
        assert!(fixed.conflict && managed.conflict);
        assert_eq!(fixed.owners, vec!["甲软件", "乙软件"]);

        let combo = Combo::parse("Ctrl+Shift+T").unwrap();
        assert!(assign_with(&home, &host, &NoProbe, "beta", "top", &[combo], &[combo]).is_err());

        let with_ext = resolve_conflicts(
            view.rows,
            &[External {
                combo,
                source: Source::System,
                candidates: vec![],
                certain: false,
                label: "Windows 保留".into(),
            }],
        );
        assert_eq!(with_ext.len(), 3);
        assert!(with_ext.iter().all(|r| r.conflict));
        assert_eq!(with_ext[0].owners, vec!["甲软件", "乙软件", "Windows 保留"]);
    }

    #[test]
    fn 单个软件出错不影响其他() {
        // 场景：一个软件的配置文件损坏无法解析，其他软件的快捷键照常列出，损坏软件的错误单独记入 errors
        let tmp = tempfile::tempdir().unwrap();
        let home = Home::new(tmp.path());
        let host = Fake::new(false, false);

        let broken = write_app(
            &home,
            "broken",
            "坏配置软件",
            r#"
[[config]]
id="c"
path="config/c.json"
[[setting]]
id="capture"
label="截图"
type="hotkey"
config="c"
key="capture"
"#,
        );
        fs::write(broken.join("config/c.json"), "{ invalid json").unwrap();

        let healthy = write_app(
            &home,
            "healthy",
            "正常软件",
            r#"
[[config]]
id="c"
path="config/c.json"
[[setting]]
id="capture"
label="截图"
type="hotkey"
config="c"
key="capture"
"#,
        );
        fs::write(healthy.join("config/c.json"), r#"{"capture":"F8"}"#).unwrap();

        let view = overview_with(&home, &host, &NoProbe);
        assert_eq!(view.rows.len(), 1);
        assert_eq!(view.rows[0].app_id, "healthy");
        assert_eq!(view.rows[0].combo, Some(Combo::parse("F8").unwrap()));
        assert_eq!(view.errors.len(), 1);
        assert_eq!(view.errors[0].folder, "broken");
    }

    #[test]
    fn 清空对方后写入() {
        // 场景：改为别人占用的组合并选择清空对方，对方仅移除冲突的这一组并保留其余组合与字段，自己写入成功并返回需重启的软件且记录动态
        let tmp = tempfile::tempdir().unwrap();
        let home = Home::new(tmp.path());
        let host = Fake::new(true, false);

        let other = write_app(
            &home,
            "other",
            "对方软件",
            r#"
[[config]]
id="c"
path="config/c.json"
apply="restart"
[[setting]]
id="capture"
label="截图"
type="hotkey"
hotkey_format="portable-list"
config="c"
key="capture"
"#,
        );
        fs::write(other.join("app/demo.exe"), []).unwrap();
        fs::write(
            other.join("config/c.json"),
            r#"{"capture":[{"portable":"F1","keep":1},{"portable":"F3","keep":2}]}"#,
        )
        .unwrap();

        let demo = write_app(
            &home,
            "demo",
            "当前软件",
            r#"
[[config]]
id="c"
path="config/c.json"
apply="hot"
[[setting]]
id="show"
label="显示"
type="hotkey"
config="c"
key="show"
"#,
        );
        fs::write(demo.join("app/demo.exe"), []).unwrap();
        fs::write(demo.join("config/c.json"), r#"{"show":""}"#).unwrap();

        let f3 = Combo::parse("F3").unwrap();
        let restart = assign_with(&home, &host, &NoProbe, "demo", "show", &[f3], &[f3]).unwrap();
        assert_eq!(restart, vec!["other"]);

        let other_json: Value =
            serde_json::from_str(&fs::read_to_string(other.join("config/c.json")).unwrap())
                .unwrap();
        assert_eq!(
            other_json,
            json!({"capture": [{"portable": "F1", "keep": 1}]})
        );
        let demo_json: Value =
            serde_json::from_str(&fs::read_to_string(demo.join("config/c.json")).unwrap()).unwrap();
        assert_eq!(demo_json, json!({"show": "F3"}));

        let records = activity::recent(&home, 10).unwrap();
        assert_eq!(records.len(), 2);
        assert!(records.iter().all(|r| r.ok && r.action == "set_setting"));

        let view = overview_with(&home, &host, &NoProbe);
        assert!(view.rows.iter().all(|r| !r.conflict));
    }

    #[test]
    fn 删掉前一组时其余组保留各自的字段() {
        // 场景：列表里有两组快捷键，各带自己的附加字段，删掉第一组或在前面加一组，留下的组仍带自己的字段
        let (_tmp, h, dir) = app(THREE_FORMATS);
        let path = dir.join("config/data.json");
        let read =
            || -> Value { serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap() };
        let original =
            r#"{"capture":[{"portable":"F1","keep":1},{"portable":"control+f3","keep":2}]}"#;
        fs::write(&path, original).unwrap();
        settings::set(&h, "demo", "as-list", json!(["Ctrl+F3"])).unwrap();
        assert_eq!(
            read()["capture"],
            json!([{"portable": "Ctrl+F3", "keep": 2}])
        );
        settings::set(&h, "demo", "as-list", json!(["F8", "Ctrl+F3"])).unwrap();
        assert_eq!(
            read()["capture"],
            json!([{"portable": "F8"}, {"portable": "Ctrl+F3", "keep": 2}])
        );
    }

    #[test]
    fn 多个冲突时相同组合相邻() {
        // 场景：两个软件有两组相同的组合，总表里相同组合的行挨在一起
        let tmp = tempfile::tempdir().unwrap();
        let home = Home::new(tmp.path());
        for (id, name) in [("alpha", "甲软件"), ("beta", "乙软件")] {
            write_app(
                &home,
                id,
                name,
                "[[hotkey]]\nid='one'\nlabel='一'\nkeys='F8'\n[[hotkey]]\nid='two'\nlabel='二'\nkeys='F9'\n",
            );
        }
        let combos: Vec<_> = overview_with(&home, &Fake::new(false, false), &NoProbe)
            .rows
            .iter()
            .map(|row| row.combo.unwrap().to_string())
            .collect();
        assert_eq!(combos, ["F8", "F8", "F9", "F9"]);
    }

    #[test]
    fn 写入失败时恢复对方() {
        // 场景：先清空对方的冲突组合后，当前软件因配置结构不符写入失败，对方配置文件恢复原样
        let tmp = tempfile::tempdir().unwrap();
        let home = Home::new(tmp.path());
        let host = Fake::new(false, false);

        let other = write_app(
            &home,
            "other",
            "对方软件",
            r#"
[[config]]
id="c"
path="config/c.json"
[[setting]]
id="capture"
label="截图"
type="hotkey"
hotkey_format="portable-list"
config="c"
key="capture"
"#,
        );
        let original = br#"{"capture":[{"portable":"F1","keep":1},{"portable":"F3","keep":2}]}"#;
        let other_path = other.join("config/c.json");
        fs::write(&other_path, original).unwrap();

        let demo = write_app(
            &home,
            "demo",
            "当前软件",
            r#"
[[config]]
id="c"
path="config/c.yaml"
[[setting]]
id="show"
label="显示"
type="hotkey"
config="c"
key="missing.show"
"#,
        );
        fs::write(demo.join("config/c.yaml"), "unrelated: true\n").unwrap();

        let f3 = Combo::parse("F3").unwrap();
        assert!(assign_with(&home, &host, &NoProbe, "demo", "show", &[f3], &[f3]).is_err());
        assert_eq!(fs::read(&other_path).unwrap(), original);

        let view = overview_with(&home, &host, &NoProbe);
        let combos: Vec<_> = view
            .rows
            .iter()
            .filter(|r| r.app_id == "other")
            .filter_map(|r| r.combo)
            .map(|c| c.to_string())
            .collect();
        assert_eq!(combos, vec!["F1", "F3"]);
    }

    #[test]
    fn 读不懂的值不当成没设() {
        // 场景：配置文件中的快捷键原值无法识别时，总表报告读不出且不可改写，设置视图不回退默认值也不当成空数组
        let (_tmp, h, dir) = app(r#"
[[config]]
id="data"
path="config/data.json"
[[setting]]
id="bad-text"
label="未知文本"
type="hotkey"
default=["F9"]
config="data"
key="bad_text"
[[setting]]
id="bad-list"
label="未知列表"
type="hotkey"
hotkey_format="portable-list"
config="data"
key="bad_list"
[[setting]]
id="bad-num"
label="未知数字"
type="hotkey"
hotkey_format="hotkeyf"
config="data"
key="bad_num"
[[setting]]
id="empty-text"
label="未设文本"
type="hotkey"
config="data"
key="empty_text"
"#);
        let original =
            br#"{"bad_text":"MouseWheelUp","bad_list":[{"unknown":1}],"bad_num":255,"empty_text":""}"#;
        let path = dir.join("config/data.json");
        fs::write(&path, original).unwrap();

        let host = Fake::new(false, false);
        let view = overview_with(&h, &host, &NoProbe);
        assert_eq!(view.rows.len(), 4);
        for id in ["bad-text", "bad-list", "bad-num"] {
            let row = view.rows.iter().find(|r| r.id == id).unwrap();
            assert_eq!(row.combo, None);
            assert!(!row.editable);
            assert!(
                row.error.as_deref().is_some_and(|e| e.contains("读不出")),
                "{id}: {:?}",
                row.error
            );
        }
        let empty = view.rows.iter().find(|r| r.id == "empty-text").unwrap();
        assert_eq!(empty.combo, None);
        assert_eq!(empty.error, None);
        assert!(empty.editable);

        let desc = settings::describe(&h, "demo").unwrap();
        let settings = &desc.configs[0].settings;
        assert_eq!(settings[0].value, Value::Null);
        assert!(!settings[0].is_default);
        assert_eq!(settings[1].value, Value::Null);
        assert_eq!(settings[2].value, Value::Null);
        assert_eq!(settings[3].value, json!([]));

        assert!(settings::set(&h, "demo", "bad-text", json!(["F8"])).is_err());
        assert_eq!(fs::read(&path).unwrap(), original);
    }

    #[test]
    fn 外部占用列入总表() {
        // 场景：外部软件占用的组合列在总表且不能修改，运行中的 aineo 软件自己占用的组合不重复列出外部占用
        let tmp = tempfile::tempdir().unwrap();
        let home = Home::new(tmp.path());
        let dir = write_app(
            &home,
            "alpha",
            "甲软件",
            r#"
[[config]]
id="c"
path="config/c.json"
[[setting]]
id="capture"
label="截图"
type="hotkey"
config="c"
key="capture"
"#,
        );
        fs::write(dir.join("config/c.json"), r#"{"capture":"Ctrl+Alt+K"}"#).unwrap();
        let exe = dir.join("app/demo.exe");
        fs::write(&exe, []).unwrap();
        let exe = crate::registry::canonicalize(&exe).unwrap();
        let host = Fake::running_at(exe);

        let own = Combo::parse("Ctrl+Alt+K").unwrap();
        let external = Combo::parse("F8").unwrap();
        let probe = FakeProbe::new(&[own, external], vec![]);
        let view = overview_with(&home, &host, &probe);
        assert!(view.errors.is_empty());

        let alpha = view.rows.iter().find(|row| row.app_id == "alpha").unwrap();
        assert_eq!(alpha.combo, Some(own));
        assert!(!alpha.conflict);
        assert_eq!(alpha.owners, vec!["甲软件"]);
        assert!(
            !view
                .rows
                .iter()
                .any(|row| row.source == Source::External && row.combo == Some(own))
        );

        let ext = view
            .rows
            .iter()
            .find(|row| row.source == Source::External)
            .unwrap();
        assert_eq!(ext.combo, Some(external));
        assert!(
            ext.app_id.is_empty()
                && ext.app_name.is_empty()
                && ext.id.is_empty()
                && ext.label.is_empty()
        );
        assert!(!ext.editable);
        assert!(ext.candidates.is_empty());
        assert!(!ext.certain);

        let f9 = Combo::parse("F9").unwrap();
        assert!(assign_with(&home, &host, &probe, "alpha", "capture", &[f9], &[external]).is_err());
    }

    #[test]
    fn 被外部占用标冲突() {
        // 场景：aineo 里的软件没在运行，它声明的组合被外部软件占用，标为冲突并给出占用者名字
        let tmp = tempfile::tempdir().unwrap();
        let home = Home::new(tmp.path());
        let host = Fake::new(false, false);
        let dir = write_app(
            &home,
            "alpha",
            "甲软件",
            r#"
[[config]]
id="c"
path="config/c.json"
[[setting]]
id="capture"
label="截图"
type="hotkey"
config="c"
key="capture"
"#,
        );
        fs::write(dir.join("config/c.json"), r#"{"capture":"Ctrl+Alt+K"}"#).unwrap();

        let key = Combo::parse("Ctrl+Alt+K").unwrap();
        let program = r"C:\Tools\snip\snip.exe";
        let mut saved = BTreeMap::new();
        saved.insert(
            key,
            owner::Owner {
                candidates: vec![program.into()],
                certain: true,
            },
        );
        owner::save(&home, &saved).unwrap();
        let probe = FakeProbe::new(
            &[key],
            vec![owner::Process {
                pid: 10,
                started_at: 50,
                program: program.into(),
            }],
        );
        let view = overview_with(&home, &host, &probe);
        assert!(view.errors.is_empty());

        let alpha = view.rows.iter().find(|row| row.app_id == "alpha").unwrap();
        assert!(alpha.conflict);
        assert_eq!(alpha.owners, vec!["甲软件", "snip"]);
        let ext = view
            .rows
            .iter()
            .find(|row| row.source == Source::External && row.combo == Some(key))
            .unwrap();
        assert!(ext.conflict);
        assert_eq!(ext.candidates, vec!["snip"]);
        assert!(ext.certain);
        assert_eq!(ext.owners, vec!["甲软件", "snip"]);
    }

    #[test]
    fn 占用者是aineo软件时用软件名() {
        // 场景：占用者的程序路径对应正在运行的 aineo 软件，外部占用候选显示该软件的名字
        let tmp = tempfile::tempdir().unwrap();
        let home = Home::new(tmp.path());
        let dir = write_app(&home, "beta", "乙软件", "");
        let exe = dir.join("app/demo.exe");
        fs::write(&exe, []).unwrap();
        let exe = crate::registry::canonicalize(&exe).unwrap();
        let host = Fake::running_at(exe.clone());

        let key = Combo::parse("F8").unwrap();
        let program = exe.to_string_lossy().into_owned();
        let mut saved = BTreeMap::new();
        saved.insert(
            key,
            owner::Owner {
                candidates: vec![program.clone()],
                certain: true,
            },
        );
        owner::save(&home, &saved).unwrap();
        let probe = FakeProbe::new(
            &[key],
            vec![owner::Process {
                pid: 10,
                started_at: 50,
                program,
            }],
        );
        let view = overview_with(&home, &host, &probe);
        let ext = view
            .rows
            .iter()
            .find(|row| row.source == Source::External && row.combo == Some(key))
            .unwrap();
        assert_eq!(ext.candidates, vec!["乙软件"]);
        assert!(ext.certain);
    }

    #[test]
    fn 系统保留的组合有提示() {
        // 场景：把快捷键改成 Windows 保留的组合，保存仍允许，检查时返回系统保留提示
        let tmp = tempfile::tempdir().unwrap();
        let home = Home::new(tmp.path());
        let host = Fake::new(false, false);
        let dir = write_app(
            &home,
            "alpha",
            "甲软件",
            r#"
[[config]]
id="c"
path="config/c.json"
apply="hot"
[[setting]]
id="capture"
label="截图"
type="hotkey"
config="c"
key="capture"
"#,
        );
        fs::write(dir.join("config/c.json"), r#"{"capture":"F9"}"#).unwrap();
        let reserved = Combo::parse("F12").unwrap();
        assert!(is_system_reserved(reserved));
        assert!(is_system_reserved(Combo::parse("Win+K").unwrap()));
        assert!(is_system_reserved(Combo::parse("Alt+Tab").unwrap()));
        for text in ["Ctrl+Alt+K", "Shift+F12", "Ctrl+Alt+Space", "Ctrl+Alt+F4"] {
            assert!(!is_system_reserved(Combo::parse(text).unwrap()), "{text}");
        }

        let hits = check_with(&home, &host, &NoProbe, "alpha", "capture", &[reserved]).unwrap();
        assert!(hits.iter().any(|row| {
            row.source == Source::System
                && row.combo == Some(reserved)
                && row.label.contains("Windows 保留")
        }));

        assign_with(&home, &host, &NoProbe, "alpha", "capture", &[reserved], &[]).unwrap();
        let saved: Value =
            serde_json::from_str(&fs::read_to_string(dir.join("config/c.json")).unwrap()).unwrap();
        assert_eq!(saved["capture"], "F12");
    }
}
