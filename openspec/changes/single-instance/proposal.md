# single-instance：aineo 桌面只允许一个实例，再次打开时唤起已有窗口（修 #009）

用户已批准，直接开工。tray-hub 把关窗改成了隐藏到托盘，做得很顺手，这单补上它缺的单实例保护。

## 背景（已核实）
- 真机上同时跑着两个 aineo-desktop（pid 2960 和 32888），托盘里出现两个图标（#009）。
- `apps/desktop/src-tauri/src/main.rs` 没有单实例保护。

## 要做
1. 用 `tauri-plugin-single-instance`（主会话已加依赖）。第二个实例启动时，第一个实例收到回调：
   - 参数不含 `--tray` 时，显示主窗口、取消最小化、调到前台；
   - 含 `--tray` 时什么都不做（开机自启又被手动触发的情况）。
   - 第二个实例随即退出。
2. 把「根据参数决定是否唤起窗口」抽成纯函数 `should_show(args: &[String]) -> bool`，与 main.rs 里已有的 `--tray` 判断共用。
3. 单实例插件必须是第一个注册的插件（插件文档要求）。

## 不做
- CLI 和 MCP 的多实例，它们本来就应该能同时跑多个。

## 场景清单
- 场景 1：参数为空、带一个文件路径 → 唤起窗口；含 `--tray` → 不唤起 → `aineo_desktop::tests::再次启动是否唤起窗口`（issue #009）

## 依赖
- `tauri-plugin-single-instance`：Tauri 官方单实例插件，主会话已加入 aineo-desktop。
