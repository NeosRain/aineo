## 范围
- `crates/aineo-core/src/manifest.rs`、`settings.rs`、`settings/`、`check.rs`、`check/tests.rs`；编译需要时可给其他文件里构造 `Setting`、`SettingView` 的测试补字段
- `crates/aineo-cli/src/main.rs`（`settings` 的文本输出）、`crates/aineo-cli/tests/`
- `crates/aineo-mcp/src/lib.rs`（只改 `get_settings` 的说明）
- `apps/desktop/src/SettingsRows.tsx`、`model/settings.ts`、`i18n.ts`、`style.css` 及对应测试
- `docs/integration.md`
- `openspec/changes/setting-default/report.md`
## 步骤
- [ ] 1. 按场景清单写测试（首行 `// 场景：…（issue #017）`），跑一遍确认失败（红），输出贴进 report.md
- [ ] 2. 一次一个场景写最少实现变绿
- [ ] 3. 全绿后整理（不改行为），再改文档
## 注意
- 现有测试的期望值不改；`groupSummary` 现有用例里没有 null 布尔项，应全部保持。
- 不加依赖。测试只用临时目录。
## 验收
- [ ] 场景清单的测试全部变绿 + `cargo xtask gate` 通过（门禁由主会话跑）
