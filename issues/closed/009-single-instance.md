# 009 aineo 桌面可以同时开多个，托盘出现多个图标
- 版本/设备：main 425ff93 · NeosPC
- 复现：1. 打开 aineo（关窗后留在托盘） 2. 再双击 aineo-desktop.exe
- 期望 / 实际：期望把已有窗口调到前台；实际又开一个进程，托盘两个图标（真机 pid 2960 与 32888 同时在跑）
- 模块：apps/desktop/src-tauri/src/main.rs
- 根因：没有单实例保护；关窗改成隐藏到托盘后问题被放大
- 关联：无

修复：3d36eee · 测试：aineo_desktop::tests::再次启动是否唤起窗口 · 版本：main
