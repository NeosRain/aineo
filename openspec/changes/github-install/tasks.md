## 范围

- `crates/aineo-core/`
- `crates/aineo-cli/`
- `docs/manifest.md`（补两种新来源）
- `openspec/changes/github-install/report.md`

## 步骤

- [ ] 1. 先搭测试夹具（tiny_http 假 GitHub、临时裸仓库、构造 zip），写场景测试，跑一遍确认失败（红），输出贴进 report.md
- [ ] 2. 一次一个场景写最少实现变绿
- [ ] 3. 全绿后整理，`cargo fmt --all`、`cargo clippy --workspace --all-targets -- -D warnings`
- [ ] 4. 回写 `docs/manifest.md`

## 验收

- [ ] 场景 17–29 的测试全部变绿；测试不访问外网
- [ ] `cargo xtask gate` 通过（主会话跑）

## 注意

另一单 launch 同时在做，也会改 `crates/aineo-cli/src/main.rs` 与 `lib.rs`：你只加自己的子命令和模块导出，不要重排已有代码，方便合并。
