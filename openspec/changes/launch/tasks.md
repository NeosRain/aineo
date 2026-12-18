## 范围

- `crates/aineo-core/`
- `crates/aineo-cli/`
- `openspec/changes/launch/report.md`

## 步骤

- [ ] 1. 先写 `aineo-test-app` 和场景测试，跑一遍确认失败（红），输出贴进 report.md
- [ ] 2. 一次一个场景写最少实现变绿
- [ ] 3. 全绿后整理，`cargo fmt --all`、`cargo clippy --workspace --all-targets -- -D warnings`

## 验收

- [ ] 场景 12–16d 的测试全部变绿；测试结束不得留下在跑的子进程
- [ ] `cargo xtask gate` 通过（主会话跑）

## 注意

另一单 github-install 同时在做，也会改 `crates/aineo-cli/src/main.rs` 与 `lib.rs`：你只加自己的子命令和模块导出，不要重排已有代码，方便合并。
