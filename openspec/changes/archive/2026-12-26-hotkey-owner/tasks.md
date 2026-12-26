# hotkey-owner 任务

## 范围

- `crates/aineo-handles/src/`
- `crates/aineo-core/src/hotkeys.rs`、`crates/aineo-core/src/hotkeys/`
- `apps/desktop/src-tauri/src/main.rs`（只加启动后台线程的调用）
- `docs/integration.md`、`openspec/changes/hotkey-owner/report.md`

## 步骤

- [x] 1. 按场景清单写测试，跑一遍确认失败（红），输出贴进 report.md
- [x] 2. 一次一个场景写最少实现变绿
- [x] 3. 更新范围里列出的文档
- [x] 4. 全绿后整理，不改行为，绿的输出贴进 report.md

沙箱里真实 taskkill 会被拒绝，原有停止进程的测试可能失败，报告注明即可，不放宽断言。不碰 `D:\app\aineo`，不改用户的真实配置。

## 验收

- [x] 场景清单的测试全部变绿 + `cargo xtask gate` 通过（门禁由主会话跑）
