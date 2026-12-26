/// CLI、MCP 与新软件 AINEO.md 的唯一来源。
pub const GUIDE: &str = include_str!("../../../docs/integration.md");
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn 接入规范示例清单都能解析() {
        // 场景：读出接入规范的所有 toml 代码块，包括界面与分组在内的完整示例均可解析
        let blocks: Vec<_> = GUIDE
            .split("```toml")
            .skip(1)
            .map(|part| part.split_once("```").unwrap().0)
            .collect();
        let ids = ["collector", "tabletcam", "toggletaskbar"];
        assert_eq!(blocks.len(), ids.len());
        for (block, id) in blocks.into_iter().zip(ids) {
            crate::manifest::Manifest::parse(block, id).unwrap();
        }
    }
}
