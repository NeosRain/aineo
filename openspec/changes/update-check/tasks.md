## 范围
- `crates/aineo-core/src/updates.rs`、`crates/aineo-core/src/updates/`、`crates/aineo-core/src/self_update.rs`、`crates/aineo-core/src/self_update/`、`crates/aineo-core/src/lib.rs`、`crates/aineo-core/src/prefs.rs`、`crates/aineo-core/src/install.rs`（仅开放版本信息）、`crates/aineo-core/src/tray.rs`、`crates/aineo-core/src/tray/`
- `crates/aineo-cli/src/main.rs`、`crates/aineo-cli/tests/cli.rs`、`crates/aineo-cli/tests/self_update.rs`、`crates/aineo-mcp/src/`
- `apps/desktop/src-tauri/src/main.rs`、`apps/desktop/src-tauri/src/tray.rs`、`apps/desktop/src/App.tsx`、`apps/desktop/src/Detail.tsx`、`apps/desktop/src/i18n.ts`、`apps/desktop/src/model/updates.ts`、`apps/desktop/src/model/updates.test.ts`
- `docs/install.md`
- 不加依赖；不改 `install.ps1` 的行为（只 include_str!）。测试不得替换真实 aineo、不得访问真实 GitHub、只停止测试自己起的进程。

## 步骤
- [ ] 1. 按场景清单写测试，跑一遍确认失败（红），输出贴进 report.md
- [ ] 2. 一次一个场景写最少实现变绿
- [ ] 3. 全绿后整理（不改行为）

## 验收
- [ ] 场景清单的测试全部变绿 + `cargo xtask gate` 通过（门禁由主会话跑）
