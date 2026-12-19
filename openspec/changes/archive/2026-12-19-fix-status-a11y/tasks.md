## 范围
- `crates/aineo-core/src/**`、`crates/aineo-cli/src/**`、`crates/aineo-cli/tests/**`、`crates/aineo-mcp/src/**`
- `apps/desktop/src/**`、`apps/desktop/src-tauri/src/**`
- 不动依赖文件。若 vitest 组件渲染测试缺 `@testing-library/react`/`jsdom`，在 report.md 说明，改用把「按钮名称」抽成纯函数测试，不加依赖。

## 步骤
- [ ] 1. 按场景清单写测试，跑一遍确认失败（红），输出贴进 report.md
- [ ] 2. 一次一个场景写最少实现变绿
- [ ] 3. 全绿后整理（不改行为）

## 验收
- [ ] 场景测试全部变绿 + `cargo xtask gate` 通过（门禁由主会话跑）
