## 范围
- `crates/aineo-core/src/launch/matching.rs`、`crates/aineo-core/src/launch.rs`（只加测试）
- `crates/aineo-core/src/toggle.rs`（只加测试）
- `crates/aineo-core/src/check.rs`、`crates/aineo-core/src/check/tests.rs`
- `docs/manifest.md`、`docs/integration.md`
- `openspec/changes/bundled-args-match/report.md`
## 步骤
- [ ] 1. 按场景清单写测试（中文名，首行 `// 场景：…（issue #016）`），跑一遍确认失败（红），输出贴进 report.md。场景 3 现在就是绿的，用来防止改过头，如实写明
- [ ] 2. 一次一个场景写最少实现变绿
- [ ] 3. 全绿后整理（不改行为），再改两份文档
## 注意
- 现有的识别测试（issue #004、#014）一条都不改。
- 测试只用临时目录和假 Host，不启动真实软件。
- 错误和体检结果里不出现参数原文。
## 验收
- [ ] 场景清单的测试全部变绿 + `cargo xtask gate` 通过（门禁由主会话跑）
