## 范围
- `crates/aineo-core/src/**`、`crates/aineo-cli/src/**`、`crates/aineo-cli/tests/**`、`crates/aineo-mcp/**`
- `apps/desktop/src/**`、`apps/desktop/src-tauri/src/**`
- 不动依赖文件

## 步骤
- [ ] 1. 按场景清单写测试，跑一遍确认失败（红），把输出贴进 report.md，没有红的输出审查直接打回
- [ ] 2. 一次做一个场景：error 字段 → actor 标注 → query 分页 → 裁剪 → CLI → MCP → 桌面动态页 → 详情分组
- [ ] 3. 全绿后整理代码（不改行为）

## 验收
- [ ] 场景测试全部变绿，`cargo xtask gate` 通过（门禁由主会话跑）
- [ ] 主会话真机截动态页（浅色、深色各一张）
