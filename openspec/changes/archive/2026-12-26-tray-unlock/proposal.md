# tray-unlock：没适配托盘的软件，开关、设置和操作也能在托盘里直接点

用户已批准，直接开工。上一单 tray-groups 把建菜单项的逻辑抽成一个 `append_item`，普通项和分组共用，这次几乎不用动它。

## 背景（已核实）

- 软件清单没写 `tray = true` 时，`crates/aineo-core/src/tray.rs` 把它的开关、设置、操作标成 `enabled: false`，名字后加「（未适配）」；`apps/desktop/src-tauri/src/tray.rs` 的 `execute()` 执行前再拦一次。
- 真机上几乎所有软件都没适配，分组后的菜单基本是灰的。同样的项在详情页、命令行、MCP 都能改，托盘走的也是同一套函数，校验、备份、接管确认都在里面，这层限制没有保护作用。

## 要做

- `crates/aineo-core/src/tray.rs`：去掉按适配禁用；`name` 直接用清单里的名字。`Item.enabled` 不再有假值，删掉这个字段。`TrayApp.adapted` 保留，仍表示软件会不会让出自己的图标。
- `apps/desktop/src-tauri/src/tray.rs`：删掉 `execute()` 里的适配检查，和 `append_item` 里随 `enabled` 走的分支。需要接管的开关照旧打开主窗口请用户确认，不改。
- `docs/integration.md`「托盘托管」一节：改成所有软件的功能都能在托盘里点，`tray = true` 只决定从 aineo 启动时是否让出自己的图标。`get_tray_menu` 的工具说明如与新行为不符一并改。

## 不做

- 不改哪些软件会列在托盘里，不改分组规则、符号、悬停提示。
- 不改 `AINEO_TRAY` 的注入和「收进溢出区」，它们仍看 `tray`。
- 不新增依赖，不改版本号。

## 场景清单

1. 没适配的软件，看它的托盘菜单，名字后面没有「（未适配）」，`adapted` 仍为假。`aineo_core::tray::tests::未适配软件显示原名`
2. 没适配的软件，它的开关、设置、操作和适配过的软件列得一样，菜单项里没有 `enabled` 字段。`aineo_core::tray::tests::未适配软件的功能与适配软件相同`（取代 `未适配软件功能灰显`，需求已变）
3. 用 `aineo tray` 打印没适配的软件，名字是原名，操作项没有禁用标记。更新 `aineo-cli/tests/cli.rs` 的 `打印托盘菜单`（需求已变）

其余旧测试只随字段删除调整，行为期望不变。

## 决策

- 托盘里能不能点，不再看软件是否适配。适配只管图标归谁。补充 ADR-0012。

## 验收

场景测试全绿，门禁通过（门禁由主会话跑）。
