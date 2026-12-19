## 范围

- `crates/aineo-mcp/`
- `crates/aineo-core/src/activity.rs`、`crates/aineo-core/src/lib.rs`（只加 `pub mod activity;`）
- `crates/aineo-cli/src/main.rs`（只加 `mcp` 子命令）、`crates/aineo-cli/tests/mcp.rs`
- `openspec/changes/mcp-server/report.md`

## 步骤

- [ ] 1. 先写场景测试，跑一遍确认失败（红），输出贴进 report.md
- [ ] 2. 一次一个场景写最少实现变绿
- [ ] 3. 全绿后整理，`cargo fmt --all`、`cargo clippy --workspace --all-targets -- -D warnings`

## 验收

- [ ] 场景 1–7 全部变绿；测试不留子进程
- [ ] `cargo xtask gate` 通过（主会话跑）

## 注意

register-naming、desktop-v1 同时在做。rmcp 的 API 以本机 cargo 缓存里的源码为准（沙箱不能联网），不要凭印象写。
