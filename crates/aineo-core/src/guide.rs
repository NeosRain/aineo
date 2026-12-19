/// CLI、MCP 与新软件 AINEO.md 的唯一来源。
pub const GUIDE: &str = include_str!("../../../docs/integration.md");
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn 接入规范示例清单都能解析() {
        // 场景：读出接入规范的所有 toml 代码块，两个完整示例均可解析
        let blocks: Vec<_> = GUIDE
            .split("```toml")
            .skip(1)
            .map(|part| part.split_once("```").unwrap().0)
            .collect();
        assert_eq!(blocks.len(), 2);
        for (block, id) in blocks.into_iter().zip(["tabletcam", "toggletaskbar"]) {
            crate::manifest::Manifest::parse(block, id).unwrap();
        }
    }
}
