use crate::manifest::Setting;
use saphyr_parser::{Event, Parser, ScalarStyle, Span};
use serde_json::{Number, Value};
use std::collections::HashMap;

pub(crate) struct Yaml {
    source: String,
    nodes: Vec<Node>,
}

// 容器只存子节点下标。键和序列下标分开，避免把含点的键误当成嵌套路径。
enum Node {
    Mapping(HashMap<String, usize>),
    Sequence(Vec<usize>),
    Scalar(Scalar),
    Alias,
}

struct Scalar {
    value: Value,
    style: ScalarStyle,
    span: Span,
    protected: bool,
}

fn plain(text: &str) -> Value {
    match text {
        "" | "~" | "null" | "Null" | "NULL" => Value::Null,
        "true" | "True" | "TRUE" => Value::Bool(true),
        "false" | "False" | "FALSE" => Value::Bool(false),
        _ => {
            let n = if let Some(hex) = text.strip_prefix("0x") {
                u64::from_str_radix(hex, 16).ok().map(Number::from)
            } else if let Some(octal) = text.strip_prefix("0o") {
                u64::from_str_radix(octal, 8).ok().map(Number::from)
            } else {
                text.parse::<i64>()
                    .ok()
                    .map(Number::from)
                    .or_else(|| text.parse::<u64>().ok().map(Number::from))
                    .or_else(|| text.parse::<f64>().ok().and_then(Number::from_f64))
            };
            n.map(Value::Number).unwrap_or_else(|| text.into())
        }
    }
}

// 超出 JSON 数值范围的文本仍可能被其他 YAML 读取器识别成数字。
fn numeric_text(s: &str) -> bool {
    matches!(
        s.trim_start_matches(['+', '-'])
            .to_ascii_lowercase()
            .as_str(),
        ".inf" | ".nan"
    ) || (s.contains(['e', 'E']) && s.parse::<f64>().is_ok())
        || s.strip_prefix("0x")
            .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_hexdigit()))
        || s.strip_prefix("0o")
            .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| matches!(b, b'0'..=b'7')))
}

fn render(value: &Value) -> String {
    if let Value::String(s) = value
        && s.trim() == s
        && !s.starts_with(['-', '?', ':', '!', '&', '*', '|', '>', '%', '@', '`'])
        && !s.contains([':', '#', ',', '[', ']', '{', '}', '"', '\'', '\\'])
        && !s.contains(char::is_control)
        && !numeric_text(s)
        && plain(s).is_string()
    {
        return s.clone();
    }
    // JSON 双引号和转义适用于 YAML 1.2，另转义 JSON 允许原样输出的控制字符。
    let mut text = value.to_string();
    while let Some(c) = text.chars().find(|c| c.is_control()) {
        text = text.replace(c, &format!("\\u{:04x}", c as u32));
    }
    text
}

impl Yaml {
    pub fn parse(source: &str) -> Result<Self, String> {
        let mut nodes = Vec::new();
        let mut stack: Vec<(usize, bool)> = Vec::new();
        let mut key = None;
        let mut started = false;
        for event in Parser::new_from_str(source.trim_start_matches('\u{feff}')) {
            let (event, span) = event.map_err(|e| format!("YAML 格式错误：{e}"))?;
            match event {
                Event::DocumentStart(_) => {
                    if started {
                        return Err("无法保留原文修改 YAML 设置项：不支持多个文档".into());
                    }
                    started = true;
                    continue;
                }
                Event::MappingEnd | Event::SequenceEnd => {
                    stack.pop();
                    continue;
                }
                Event::StreamStart | Event::StreamEnd | Event::DocumentEnd | Event::Nothing => {
                    continue;
                }
                _ => {}
            }

            let index = nodes.len();
            let mut protected = false;
            if let Some(&(parent, inherited)) = stack.last() {
                protected = inherited;
                match &mut nodes[parent] {
                    Node::Mapping(map) => {
                        let Some(name) = key.take() else {
                            let Event::Scalar(name, ..) = event else {
                                return Err("YAML 配置只支持标量键".into());
                            };
                            key = Some(name.into_owned());
                            continue;
                        };
                        if map.insert(name, index).is_some() {
                            return Err("YAML 格式错误：映射键重复".into());
                        }
                    }
                    Node::Sequence(items) => items.push(index),
                    _ => unreachable!(),
                }
            }
            nodes.push(match event {
                Event::MappingStart(anchor, _) | Event::SequenceStart(anchor, _) => {
                    stack.push((index, protected || anchor != 0));
                    if matches!(event, Event::MappingStart(..)) {
                        Node::Mapping(HashMap::new())
                    } else {
                        Node::Sequence(Vec::new())
                    }
                }
                Event::Scalar(text, style, anchor, tag) => Node::Scalar(Scalar {
                    value: if style == ScalarStyle::Plain {
                        plain(&text)
                    } else {
                        text.into_owned().into()
                    },
                    style,
                    span,
                    protected: protected || anchor != 0 || tag.is_some(),
                }),
                Event::Alias(_) => Node::Alias,
                _ => unreachable!(),
            });
        }
        Ok(Self {
            source: source.to_owned(),
            nodes,
        })
    }

    fn node(&self, key: &str) -> Option<&Node> {
        let mut node = self.nodes.first()?;
        for part in key.split('.') {
            let index = match node {
                Node::Sequence(items) if super::document::number(part) => {
                    items.get(part.parse::<usize>().ok()?)?
                }
                Node::Mapping(map) if !super::document::number(part) => map.get(part)?,
                _ => return None,
            };
            node = &self.nodes[*index];
        }
        Some(node)
    }

    fn scalar(&self, key: &str) -> Option<&Scalar> {
        match self.node(key)? {
            Node::Scalar(s) => Some(s),
            _ => None,
        }
    }

    pub(super) fn lookup(&self, key: &str) -> Option<Result<Value, &'static str>> {
        Some(match self.node(key)? {
            Node::Scalar(s) => Ok(s.value.clone()),
            _ => Err("不是可读取的 YAML 标量"),
        })
    }

    pub fn get(&self, key: &str) -> Option<Value> {
        self.scalar(key).map(|s| s.value.clone())
    }

    pub fn edit(mut self, setting: &Setting, value: Value) -> Result<String, String> {
        let key = &setting.key;
        let scalar = self
            .scalar(key)
            .ok_or_else(|| format!("设置项「{}」的路径「{key}」与配置结构不符", setting.id))?;
        let unsafe_edit = || {
            format!(
                "无法保留原文修改 YAML 设置项「{}」的路径「{key}」",
                setting.id
            )
        };
        if scalar.protected {
            return Err(unsafe_edit());
        }
        let mut replacement = render(&value);
        let range = scalar
            .range(&self.source, &mut replacement)
            .ok_or_else(unsafe_edit)?;
        self.source.replace_range(range, &replacement);
        let check = Self::parse(&self.source).map_err(|e| format!("{}：{e}", unsafe_edit()))?;
        if check.get(key).as_ref() != Some(&value) {
            return Err(unsafe_edit());
        }
        Ok(self.source)
    }
}

impl Scalar {
    fn range(&self, source: &str, replacement: &mut String) -> Option<std::ops::Range<usize>> {
        // saphyr 的下标按去掉 BOM 后的字符计，replace_range 用原文的字节下标。
        let raw = source.trim_start_matches('\u{feff}');
        let offset = |index| {
            let pos = raw
                .char_indices()
                .map(|(i, _)| i)
                .chain([raw.len()])
                .nth(index)?;
            Some(source.len() - raw.len() + pos)
        };
        let start = offset(self.span.start.index())?;
        let end = offset(self.span.end.index())?;
        let token = source.get(start..end)?;
        match self.style {
            // 空值的零宽 span 位于冒号，或序列短横线所在行的末尾。
            ScalarStyle::Plain if token.is_empty() => {
                let mut pos = if source[start..].starts_with(':') {
                    start + 1
                } else {
                    let line = source[..start].rsplit(['\r', '\n']).next()?.trim_start();
                    line.strip_prefix('-')?;
                    start - line.len() + 1
                };
                let tail = &source[pos..];
                if tail.starts_with([' ', '\t']) && !tail[1..].starts_with('#') {
                    pos += 1;
                } else {
                    replacement.insert(0, ' ');
                }
                Some(pos..pos)
            }
            ScalarStyle::Plain => Some(start..end),
            // 引号标量的 span 可能连同行尾注释。由解析器确认井号是否在引号外。
            ScalarStyle::SingleQuoted | ScalarStyle::DoubleQuoted => {
                for (i, _) in token.match_indices('#') {
                    let prefix = token[..i].trim_end();
                    if prefix.len() < i
                        && prefix.ends_with(['\'', '"'])
                        && let Some(Ok((Event::Scalar(text, style, ..), _))) =
                            Parser::new_from_str(prefix).nth(2)
                        && style == self.style
                        && self.value == text.as_ref()
                    {
                        return Some(start..start + prefix.len());
                    }
                }
                Some(start..start + token.trim_end().len())
            }
            ScalarStyle::Literal | ScalarStyle::Folded => {
                let header = token.lines().next()?;
                if let Some((indicator, _)) = header.split_once('#') {
                    replacement.push_str(&header[indicator.trim_end().len()..]);
                }
                Some(start..start + token.trim_end_matches([' ', '\t', '\r', '\n']).len())
            }
        }
    }
}
