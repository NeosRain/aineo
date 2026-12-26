# hotkey-core 任务

## 范围

- `crates/aineo-core/src/`（新模块 `hotkeys`，以及加新类型必须改到的文件）
- `crates/aineo-cli/src/main.rs`、`crates/aineo-cli/tests/cli.rs`
- `crates/aineo-mcp/src/lib.rs`（仅在设置值说明需要时）
- `apps/desktop/src/SettingsRows.tsx`、`apps/desktop/src/model/settings.ts` 及各自测试
- `docs/manifest.md`、`docs/integration.md`、`openspec/changes/hotkey-core/report.md`

## 步骤

- [ ] 1. 按场景清单写测试，跑一遍确认失败（红），输出贴进 report.md
- [ ] 2. 一次一个场景写最少实现变绿
- [ ] 3. 更新范围里列出的文档
- [ ] 4. 全绿后整理，不改行为，绿的输出贴进 report.md

沙箱里真实 taskkill 会被拒绝，原有停止进程的测试可能失败，报告注明即可，不放宽断言。不碰 `D:\app\aineo`，不改用户的真实配置。

## 验收

- [ ] 场景清单的测试全部变绿 + `cargo xtask gate` 通过（门禁由主会话跑）
