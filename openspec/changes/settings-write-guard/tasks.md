## 范围
- `crates/aineo-core/src/settings.rs`、`crates/aineo-core/src/settings/`（含 tests）
- `crates/aineo-core/src/profile.rs`、`crates/aineo-core/src/profile/tests.rs`（仅因 `problem()` 挪位置）
- `crates/aineo-cli/tests/cli.rs`
- `apps/desktop/src/model/settings.ts`、`apps/desktop/src/model/settings.test.ts`、`apps/desktop/src/SoftwareSettings.tsx`
- `docs/manifest.md`（min/max 现在也约束单项写入：改掉「现有单项设置命令保持原行为」那句）
## 步骤
- [ ] 1. 按场景清单写测试（中文函数名，首行 `// 场景：…（issue #NNN）`），跑一遍确认失败（红），输出贴进 report.md
- [ ] 2. 一次一个场景写最少实现变绿
- [ ] 3. 全绿后整理（不改行为）
## 验收
- [ ] 场景清单的测试全部变绿 + `cargo xtask gate` 通过（门禁由主会话跑）
