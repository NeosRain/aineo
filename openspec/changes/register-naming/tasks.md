## 范围

- `crates/aineo-core/src/registry.rs`、`crates/aineo-core/src/registry/`
- `crates/aineo-core/src/id.rs`
- `issues/open/001-dist-folder-id.md`（只在 report.md 里写修复说明，关闭由主会话做）
- `openspec/changes/register-naming/report.md`

## 步骤

- [ ] 1. 按场景写测试，跑一遍确认失败（红），输出贴进 report.md；场景 1 的注释写 `issue #001`
- [ ] 2. 一次一个场景写最少实现变绿
- [ ] 3. 全绿后整理，`cargo fmt --all`、`cargo clippy --workspace --all-targets -- -D warnings`

## 验收

- [ ] 场景 1–6 全部变绿；registry 原有测试全部仍绿
- [ ] `cargo xtask gate` 通过（主会话跑）

## 注意

mcp-server、desktop-v1 两单同时在做。你只改范围内文件。
