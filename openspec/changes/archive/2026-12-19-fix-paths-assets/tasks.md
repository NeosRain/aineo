## 范围

- `crates/aineo-core/src/registry.rs`、`crates/aineo-core/src/registry/`
- `crates/aineo-core/src/activity.rs`
- `crates/aineo-core/src/install.rs`、`crates/aineo-core/src/install/`
- core 里其它用到 `canonicalize()` 的地方（只换成 `dunce::canonicalize`，不改别的逻辑）
- `openspec/changes/fix-paths-assets/report.md`

issue 文件不要动，修复说明写进 report.md，关闭由主会话做。

## 步骤

- [ ] 1. 按场景写测试，跑一遍确认失败（红），输出贴进 report.md；场景 1、4 的注释分别写 `issue #002`、`issue #003`
- [ ] 2. 一次一个场景写最少实现变绿
- [ ] 3. 全绿后整理，`cargo fmt --all`、`cargo clippy --workspace --all-targets -- -D warnings`

## 验收

- [ ] 场景 1–10 全部变绿；core、cli、mcp、desktop 原有测试全部仍绿
- [ ] `cargo xtask gate` 通过（主会话跑）

## 注意

沙箱里 `taskkill` 会被拒绝，导致停止进程相关的原有测试失败——这不是你的问题，报告里注明即可，门禁由主会话在沙箱外跑。不访问真实 GitHub。
