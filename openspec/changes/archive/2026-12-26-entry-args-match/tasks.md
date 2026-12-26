## 范围
- `crates/aineo-core/src/launch.rs`、`crates/aineo-core/src/launch/`（可新建，放判断函数和测试）
- `crates/aineo-core/src/toggle.rs`、`crates/aineo-core/src/toggle/`
- `crates/aineo-core/src/manifest.rs`（仅 `process_args` 字段和校验）
- `crates/aineo-core/src/migrate/`、`crates/aineo-core/src/tray/`、`crates/aineo-core/src/settings.rs`、`crates/aineo-core/src/settings/`（仅因 `Host` 签名变化而跟改）
- 其他 crate 中仅因 `Host` 签名变化而编译不过的地方
- `docs/manifest.md`、`docs/integration.md`
## 步骤
- [ ] 1. 按场景清单写测试（中文函数名，首行 `// 场景：…（issue #014）`），跑一遍确认失败（红），输出贴进 report.md。先让假 `Host` 能给出命令行，判断仍只看 exe，这样红是断言失败而不是编译失败
- [ ] 2. 一次一个场景写最少实现变绿
- [ ] 3. 全绿后整理（不改行为）
## 注意
- 不改已有测试的期望值。
- 绝不结束不是测试自己启动的进程；不要对本机已登记的软件调用停止。
## 验收
- [ ] 场景清单的测试全部变绿 + `cargo xtask gate` 通过（门禁由主会话跑）
