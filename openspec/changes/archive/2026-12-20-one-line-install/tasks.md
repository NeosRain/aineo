## 范围
- `crates/aineo-core/src/setup.rs`、`crates/aineo-core/src/setup/`、`crates/aineo-core/src/link.rs`、`crates/aineo-core/src/lib.rs`、`crates/aineo-core/src/migrate/mod.rs`（仅 teardown 接入）
- `crates/aineo-cli/src/main.rs`、`crates/aineo-cli/tests/install_script.rs`
- `apps/desktop/src-tauri/src/main.rs`、`apps/desktop/src/App.tsx`、`apps/desktop/src/Discover.tsx`、`apps/desktop/src/i18n.ts`、`apps/desktop/src/model/link.ts`、`apps/desktop/src/model/link.test.ts`
- `install.ps1`、`xtask/src/main.rs`、`xtask/src/package.rs`、`.github/workflows/release.yml`、`docs/install.md`、`README.md`
- 不加依赖；禁止手写 zip、哈希、URL 解析之外的协议轮子（zip/哈希走 PowerShell，URL 只做前缀与分段判断）
- 测试不得改真实 PATH、注册表、开始菜单：系统改动一律走假 `System`；脚本测试必须带 `-SkipSetup` 和临时 `-Dir`

## 步骤
- [ ] 1. 按场景清单写测试，跑一遍确认失败（红），输出贴进 report.md
- [ ] 2. 一次一个场景写最少实现变绿
- [ ] 3. 全绿后整理（不改行为）

## 验收
- [ ] 场景清单的测试全部变绿 + `cargo xtask gate` 通过（门禁由主会话跑）
