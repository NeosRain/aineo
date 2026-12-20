#[derive(Debug, PartialEq, serde::Serialize, Clone)]
#[serde(tag = "kind", content = "id", rename_all = "lowercase")]
pub enum Link {
    Install(String),
    Open(String),
}

pub fn parse(url: &str) -> Result<Link, &'static str> {
    const INVALID: &str = "无法识别的链接";
    let (action, id) = url
        .strip_prefix("aineo://")
        .and_then(|s| s.split_once('/'))
        .ok_or(INVALID)?;
    let id = id.strip_suffix('/').unwrap_or(id);
    if !crate::id::is_valid_id(id) {
        return Err(INVALID);
    }
    match action {
        "install" => Ok(Link::Install(id.into())),
        "open" => Ok(Link::Open(id.into())),
        _ => Err(INVALID),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn 解析链接() {
        // 场景：安装和打开链接只取合法的软件 ID，允许一个末尾斜杠
        assert_eq!(
            parse("aineo://install/a-1").unwrap(),
            Link::Install("a-1".into())
        );
        assert_eq!(
            parse("aineo://open/my-app/").unwrap(),
            Link::Open("my-app".into())
        );
    }
    #[test]
    fn 无法识别的链接() {
        // 场景：未知动作、非法 ID、额外参数或路径一律拒绝
        for url in [
            "",
            "https://install/a",
            "aineo:open/a",
            "aineo://run/a",
            "aineo://install/",
            "aineo://install/../a",
            "aineo://open/A",
            "aineo://open/a?b",
            "aineo://open/a#x",
            "aineo://open/a//",
            "aineo://open/%61",
            "aineo://install/a/b",
        ] {
            assert_eq!(parse(url).unwrap_err(), "无法识别的链接");
        }
    }
}
