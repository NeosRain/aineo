## 范围
- `crates/aineo-core/src/check.rs`、`crates/aineo-core/src/check/`（新建）、`crates/aineo-core/src/lib.rs`（加模块声明）
- `crates/aineo-core/src/settings.rs`、`crates/aineo-core/src/settings/`（供体检用的只读函数）
- `crates/aineo-core/src/toggle.rs`、`crates/aineo-core/src/launch/matching.rs`（抽出共用判断，不改现有行为；测试用的假 Host 可扩展）
- `crates/aineo-core/src/manifest.rs`（错误带行号）、`crates/aineo-core/src/guide.rs`（测试）
- `crates/aineo-cli/src/main.rs`（`check` 命令）、`crates/aineo-cli/tests/check.rs`（新建）
- `docs/integration.md`、`docs/manifest.md`
- `openspec/changes/app-check/report.md`
## 步骤
- [ ] 1. 按场景清单写测试（中文名，首行 `// 场景：…`），跑一遍确认失败（红），输出贴进 report.md
- [ ] 2. 一次一个场景写最少实现变绿
- [ ] 3. 全绿后整理（不改行为），再改两份文档
## 注意
- 另一单 `run-handle-leak` 正在改 `main()` 开头和 `tests/cli.rs`、`tests/mcp.rs`，本单不碰这些地方。
- 测试只用临时目录和假 Host，不启动软件，不查真实的计划任务。
- 改动前先确认 `toggle`、`launch` 的现有测试是绿的，抽取共用判断后仍要全绿。
## 验收
- [ ] 场景清单的测试全部变绿 + `cargo xtask gate` 通过（门禁由主会话跑）
