use pinyin::ToPinyin;

pub(crate) fn registration_id(name: &str) -> String {
    let mut text = String::with_capacity(name.len());
    for ch in name.chars() {
        if let Some(pinyin) = ch.to_pinyin() {
            text.push_str(pinyin.plain());
        } else {
            text.push(ch);
        }
    }
    slugify(&text)
}

pub fn slugify(name: &str) -> String {
    name.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("-")
        .to_ascii_lowercase()
}

pub fn is_valid_id(id: &str) -> bool {
    (1..=64).contains(&id.len())
        && id
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 汉字转拼音后再生成id() {
        // 场景：中英数字混排时，汉字连写拼音，空格仍转为连字符
        assert_eq!(registration_id("AI 抠图2"), "ai-koutu2");
        assert_eq!(slugify("AI 抠图2"), "ai-2");
    }

    #[test]
    fn 文件夹名转成软件id() {
        // 场景：文件夹名包含大写和连续分隔符时，生成小写、去掉首尾分隔符的 ID
        assert_eq!(slugify("HotkeyHint"), "hotkeyhint");
        assert_eq!(slugify("My Tool_v2"), "my-tool-v2");
        assert_eq!(slugify("..A ___ B--"), "a-b");
        assert!(is_valid_id("a-1"));
        assert!(is_valid_id(&"a".repeat(64)));
        for bad in ["", "../other", "A", "a_b", &"x".repeat(65)] {
            assert!(!is_valid_id(bad));
        }
    }
}
