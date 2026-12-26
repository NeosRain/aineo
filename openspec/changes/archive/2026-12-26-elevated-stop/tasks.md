# elevated-stop 任务

## 范围

- `crates/aineo-core/src/toggle.rs`、`crates/aineo-core/src/toggle/`
- `crates/aineo-core/src/launch.rs`、`crates/aineo-core/src/launch/`
- `crates/aineo-core/src/migrate/autostart.rs`、`crates/aineo-core/src/migrate/mod.rs`
- `crates/aineo-cli/src/main.rs`、`crates/aineo-cli/tests/cli.rs`（仅在 autostart 命令需要时）
- `docs/integration.md`
- `openspec/changes/elevated-stop/report.md`

## 步骤

- [ ] 1. 按场景清单写测试，注释标 issue #018，跑一遍确认失败（红），输出贴进 report.md
- [ ] 2. 一次一个场景写最少实现变绿
- [ ] 3. 检查所有启动、停止入口都经过同一处判断，在 report.md 列出入口清单
- [ ] 4. 更新 `docs/integration.md`
- [ ] 5. 全绿后整理，不改行为，绿的输出贴进 report.md

沙箱里真实 taskkill 会被拒绝，原有停止进程的测试可能失败，报告注明即可，不放宽断言。不运行真实计划任务，不碰 `D:\app\aineo`。

## 验收

- [ ] 场景清单的测试全部变绿 + `cargo xtask gate` 通过（门禁由主会话跑）
