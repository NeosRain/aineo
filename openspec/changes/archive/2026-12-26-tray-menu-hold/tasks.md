## 范围
- `apps/desktop/src-tauri/src/tray.rs`
- `apps/desktop/src-tauri/src/tray/hold.rs`
- `openspec/changes/tray-menu-hold/report.md`
## 步骤
- [ ] 1. 按场景清单写测试（中文名，首行 `// 场景：…（issue #020）`）。先让状态机和命令表保持现在的行为（总是立即替换、只留当前命令），跑一遍：场景 1、2、5 必须因断言失败而红，不能是编译失败；输出贴进 report.md 的 `### 红`
- [ ] 2. 一次一个场景实现变绿，再接进 `tray.rs` 的弹出和刷新
- [ ] 3. 全绿后整理（不改行为），输出贴进 `### 绿`
## 注意
- `show_menu()` 阻塞期间不能拿着任何 `Mutex` 锁，否则主线程会死锁。
- 弹出和真实点击没法在单测里验证，在 report.md 写明，由主会话真机验收。
## 验收
- [ ] 场景清单的测试全部变绿 + `cargo xtask gate` 通过（门禁由主会话跑）
