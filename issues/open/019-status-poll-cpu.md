# #019 桌面开着时，每 3 秒刷新一次状态，持续占 CPU

- 发现：2026-12-26 装新版后量 CPU 时发现
- 复现：1. 打开桌面，停在「我的软件」或「快捷键」页。2. 量 `aineo-desktop.exe` 30–40 秒的 CPU。
- 期望 / 实际：停着不动时几乎不占 / 「我的软件」约占单核 6%，「快捷键」约 10%（两者都含快捷键监控线程的 1%）。
- 现场：真机登记 10 个软件。按线程量，开销在处理命令的工作线程上。
- 模块：`apps/desktop/src/App.tsx`（每 3 秒调 `list`）、`crates/aineo-core/src/launch.rs`（`try_status_with_host`）、`crates/aineo-core/src/hotkeys.rs`（`overview_with`）
- 根因（读代码推断，未实测）：每个软件各查一遍进程，软件越多越慢。另外「我的软件」页没判断窗口是否可见，收进托盘后可能仍在刷新；「快捷键」页已判断。
- 状态：修复中，规格见 status-poll-cpu
