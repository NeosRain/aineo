## 范围
- `crates/aineo-core/src/profile.rs`、`crates/aineo-core/src/profile/`、`crates/aineo-core/src/lib.rs`、`crates/aineo-core/src/catalog.rs`、`crates/aineo-core/src/catalog/`、`crates/aineo-core/src/settings.rs`、`crates/aineo-core/src/settings/`（仅为批量写入开放内部函数）、`crates/aineo-core/src/activity.rs`（仅 `action_name` 加中文名）
- `crates/aineo-cli/src/main.rs`、`crates/aineo-cli/tests/cli.rs`、`crates/aineo-mcp/src/`、`crates/aineo-cli/tests/mcp.rs`
- `apps/desktop/src-tauri/src/main.rs`、`apps/desktop/src/Detail.tsx`、`apps/desktop/src/App.tsx`、`apps/desktop/src/Profile*.tsx`、`apps/desktop/src/i18n.ts`、`apps/desktop/src/model/profile.ts`、`apps/desktop/src/model/profile.test.ts`、`apps/desktop/src/model/activity.ts`
- `docs/catalog.md`、`docs/manifest.md`、`docs/integration.md`
- 不加依赖；TOML/JSON 用现有 `toml`/`serde_json`，不手写解析。测试只在临时根目录里操作。

## 步骤
- [ ] 1. 按场景清单写测试，跑一遍确认失败（红），输出贴进 report.md
- [ ] 2. 一次一个场景写最少实现变绿
- [ ] 3. 全绿后整理（不改行为）

## 验收
- [ ] 场景清单的测试全部变绿 + `cargo xtask gate` 通过（门禁由主会话跑）
