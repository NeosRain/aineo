## 范围

- `apps/desktop/src/`
- `apps/desktop/src-tauri/src/`、`apps/desktop/src-tauri/capabilities/`、`apps/desktop/src-tauri/tauri.conf.json`（只在需要时调窗口或权限）
- `openspec/changes/desktop-v1/report.md`

## 步骤

- [ ] 1. 先写场景 1–10 的测试，跑一遍确认失败（红），输出贴进 report.md
- [ ] 2. 一次一个场景写最少实现变绿
- [ ] 3. 再按样图做界面（组件、样式、交互）
- [ ] 4. `pnpm --dir apps/desktop build`、`pnpm --dir apps/desktop test`、`cargo fmt --all`、`cargo clippy --workspace --all-targets -- -D warnings`

## 验收

- [ ] 场景 1–10 全部变绿；`cargo xtask gate` 通过（主会话跑）
- [ ] 主会话运行界面截图，与样图 A、B 对照无明显出入

## 注意

- 不加依赖，不改 `package.json` / `pnpm-lock.yaml` / `Cargo.toml`。
- mcp-server、register-naming 同时在做；你不改 `crates/`。
