## 范围
- `crates/aineo-core/src/**`、`crates/aineo-cli/src/**`、`crates/aineo-cli/tests/**`、`crates/aineo-mcp/src/**`
- `apps/desktop/src/**`、`apps/desktop/src-tauri/src/**`、`docs/integration.md`、`docs/manifest.md`
- 不动依赖文件（若打开网址缺 Tauri opener 插件，在 report.md 说明，改用 core 里 `explorer.exe <url>` 打开，不加依赖）

## 步骤
- [ ] 1. 按场景清单写测试，跑一遍确认失败（红），输出贴进 report.md
- [ ] 2. 一次一个场景写最少实现变绿
- [ ] 3. 全绿后整理（不改行为）

## 验收
- [ ] 场景测试全部变绿 + `cargo xtask gate` 通过（门禁由主会话跑）
