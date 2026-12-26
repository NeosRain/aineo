/// CLI、MCP 与新软件 AINEO.md 的唯一来源。
pub const GUIDE: &str = include_str!("../../../docs/integration.md");
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn 接入规范以体检收尾() {
        // 场景：AI 读接入规范第一段，最后一步要求运行体检并改到没有必须改。
        let first = GUIDE
            .lines()
            .find(|line| !line.is_empty() && !line.starts_with('#'))
            .unwrap();
        assert!(first.ends_with("运行 `aineo check <id>`，改到没有『必须改』。」"));
        assert!(GUIDE.lines().any(|line| line == "## 体检"));
    }

    #[test]
    fn 接入规范示例清单都能解析() {
        // 场景：读出接入规范的所有 toml 代码块，包括界面与分组在内的完整示例均可解析
        let blocks: Vec<_> = GUIDE
            .split("```toml")
            .skip(1)
            .map(|part| part.split_once("```").unwrap().0)
            .collect();
        let ids = ["collector", "snapper", "tabletcam", "toggletaskbar"];
        assert_eq!(blocks.len(), ids.len());
        for (block, id) in blocks.into_iter().zip(ids) {
            crate::manifest::Manifest::parse(block, id).unwrap();
        }
    }
}
