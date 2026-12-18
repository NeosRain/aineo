## 范围

- `crates/aineo-core/`
- `crates/aineo-cli/`
- `docs/manifest.md`（按最终格式回写）
- `openspec/changes/registry/report.md`

## 步骤

- [ ] 1. 按场景清单写测试（core 用 tempfile 临时目录；cli 测试用 `env!("CARGO_BIN_EXE_aineo")` + `AINEO_HOME` 指向临时目录），跑一遍确认失败（红），输出贴进 report.md
- [ ] 2. 一次一个场景写最少实现变绿
- [ ] 3. 全绿后整理（不改行为），`cargo fmt --all`、`cargo clippy --workspace --all-targets -- -D warnings`
- [ ] 4. 按最终格式回写 `docs/manifest.md`

## 验收

- [ ] 场景清单 13 条测试全部变绿
- [ ] `cargo xtask gate` 通过（主会话跑）
