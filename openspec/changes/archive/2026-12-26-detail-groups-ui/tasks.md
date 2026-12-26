## 范围
- `crates/aineo-core/src/ui.rs`（新建）、`lib.rs`、`manifest.rs`、`settings.rs`、`settings/`、`tray.rs`、`tray/tests.rs`、`toggle.rs`（仅视图带 `group` 和测试用假 Host）
- 仅因 `Manifest` 等结构体新增字段而编译不过的地方
- `crates/aineo-cli/src/main.rs`、`crates/aineo-cli/tests/`
- `apps/desktop/src-tauri/src/`、`apps/desktop/src/`
- `docs/manifest.md`、`docs/integration.md`
## 步骤
- [ ] 1. 按场景清单写测试（中文名，Rust 测试首行 `// 场景：…`），跑一遍确认失败（红），输出贴进 report.md
- [ ] 2. 一次一个场景写最少实现变绿
- [ ] 3. 全绿后按样图实现界面，再整理（不改行为）
## 注意
- 另一单 `entry-args-match` 正在改 `launch.rs`、`toggle.rs` 的进程识别和 `Host` 的进程方法，本单不碰这些，避免冲突。
- 测试用本机临时端口（端口 0）和假 Host，不启动真实软件，不真的打开浏览器。
- 界面文字放 `i18n.ts`，深浅色都用现有变量。
## 验收
- [ ] 场景清单的测试全部变绿 + `cargo xtask gate` 通过（门禁由主会话跑）
