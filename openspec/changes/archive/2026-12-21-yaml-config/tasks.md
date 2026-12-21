## 范围
- `crates/aineo-core/src/settings/`、`crates/aineo-core/src/settings.rs`
- `crates/aineo-core/src/manifest.rs`、`crates/aineo-core/src/registry.rs`
- `crates/aineo-core/src/profile/tests.rs`
- `crates/aineo-core/Cargo.toml`（只许删除 `shell-words`）、`Cargo.lock`
- `crates/aineo-core/src/guide*`、`crates/aineo-cli/tests/cli.rs`
- `docs/manifest.md`、`docs/integration.md`、`docs/BUGS.md`
## 步骤
- [ ] 1. 按场景清单写测试（中文函数名，首行 `// 场景：…`，场景 10、11 注明 issue #010），跑一遍确认失败（红），输出贴进 report.md
- [ ] 2. 一次一个场景写最少实现变绿
- [ ] 3. 全绿后整理（不改行为）；`docs/BUGS.md` 加一行：入口反斜杠被吞 → #010 → `registry::tests::入口保留反斜杠`
## 验收
- [ ] 场景清单的测试全部变绿 + `cargo xtask gate` 通过（门禁由主会话跑）
