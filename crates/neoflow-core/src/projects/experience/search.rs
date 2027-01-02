use super::{Home, Item, Result, atomic_write, checked_child, inspect, invalid, io_error, load};
use std::{collections::HashSet, fs, path::PathBuf};

fn terms(value: &str) -> impl Iterator<Item = &str> {
    value
        .split(|c: char| c.is_whitespace() || "、,，;；".contains(c))
        .filter(|part| !part.is_empty())
}

// 中文没有显式词间空格，用相邻字对做轻量排序。关键词和排除词由功能作者提供。
fn pairs(value: &str) -> HashSet<(char, char)> {
    value
        .chars()
        .zip(value.chars().skip(1))
        .filter(|(a, b)| a.is_alphanumeric() && b.is_alphanumeric())
        .collect()
}

fn score(item: &Item, query: &str, fragments: &HashSet<(char, char)>) -> usize {
    let d = &item.draft;
    if terms(&d.exclude).any(|t| query.contains(&t.to_lowercase())) {
        return 0;
    }
    let title = d.title.to_lowercase();
    let keywords = d.keywords.to_lowercase();
    let exact = query.contains(&title)
        || title.contains(query)
        || d.symbol.to_lowercase().contains(query)
        || d.source.to_lowercase().contains(query);
    let hints = terms(&keywords)
        .filter(|word| query.contains(word) || word.contains(query))
        .count();
    let context = format!("{title} {keywords} {} {}", d.summary, d.tools).to_lowercase();
    let overlap = pairs(&context).intersection(fragments).count();
    // 长句中的少量散词很容易跨场景重合。模糊匹配至少覆盖四分之一的有效字对。
    let enough = overlap >= 2 && overlap * 4 >= fragments.len();
    if !exact && hints == 0 && !enough && !context.contains(query) {
        return 0;
    }
    usize::from(exact) * 40 + hints * 10 + overlap + 1
}

pub fn search(home: &Home, query: &str) -> Result<Vec<Item>> {
    let q = query.trim().to_lowercase();
    let mut items = load(home)?;
    if !q.is_empty() {
        let fragments = pairs(&q);
        let mut ranked: Vec<_> = items
            .into_iter()
            .filter_map(|item| {
                let rank = score(&item, &q, &fragments);
                (rank > 0).then_some((rank, item))
            })
            .collect();
        ranked.sort_by_key(|(score, item)| std::cmp::Reverse((*score, item.approved)));
        items = ranked.into_iter().map(|(_, item)| item).collect();
    }
    Ok(items)
}

/// 只导出已认可的功能摘要，省略源码、项目路径、历史、批注和截图。
pub fn export(home: &Home) -> Result<PathBuf> {
    let store = super::Store::open(home, None)?;
    let root = store.home.root.join("experience-export");
    if checked_child(&root)?.is_none() {
        fs::create_dir(&root).map_err(io_error(&root))?;
    }
    if !checked_child(&root)?.is_some_and(|m| m.is_dir()) {
        return Err(invalid(&root, "导出目录不可用"));
    }
    // 每次返回独立快照，避免把旧记录和用户放入目录的其他文件一并交给第三方。
    let dir = root.join(chrono::Utc::now().format("%Y%m%d-%H%M%S-%f").to_string());
    fs::create_dir(&dir).map_err(io_error(&dir))?;
    for mut item in load(home)?.into_iter().filter(|i| i.approved) {
        inspect(&mut item, &store.board);
        if item.status != "原件一致" {
            continue;
        }
        let name = format!("{}.md", item.id);
        if !is_export(&name) {
            return Err(invalid(&dir, "经验编号无效"));
        }
        let path = dir.join(&name);
        checked_child(&path)?;
        let d = item.draft;
        atomic_write(
            &path,
            &format!(
                "# {}\n\n{}\n\n检索词 {}\n\n排除 {}\n\n编号 {}\n",
                d.title, d.summary, d.keywords, d.exclude, item.id
            ),
        )?;
    }
    Ok(dir)
}

fn is_export(name: &str) -> bool {
    name.strip_prefix('e')
        .and_then(|s| s.strip_suffix(".md"))
        .is_some_and(|s| s.len() == 24 && s.bytes().all(|b| b.is_ascii_hexdigit()))
}
