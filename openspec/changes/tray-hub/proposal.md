# tray-hub：aineo 托盘中枢——适配的软件把托盘功能交给 aineo，未适配的收进溢出区、功能灰显

用户已批准，直接开工。ui-theme 和 api-connections 已经合入，这单在它们的基础上做托盘。

## 背景（用户已定）
- 用户原话：aineo 只留一个托盘图标，里面列出启用的软件，右键或悬停展开每个软件的选项。
- 适配过的软件，从 aineo 启动时隐藏自己的托盘图标，它的功能出现在 aineo 的托盘菜单里。
- 没适配的软件，只把它的图标收进 Windows 托盘溢出区，它在菜单里的功能显示为灰色。
- Windows 11 每个托盘图标的偏好存在 `HKCU\Control Panel\NotifyIconSettings\<数字>`：
  - `ExecutablePath`：程序路径，可能以已知文件夹 GUID 开头，比如 `{6D809377-6AF0-444B-8957-A3773F02200E}` 表示 Program Files，`{7C5A40EF-A0FB-4BFC-874A-C0F2E0B9FA8E}` 表示 Program Files (x86)，`{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}` 表示 System32；
  - `IsPromoted`：DWORD，1 表示显示在任务栏上，0 表示收进溢出区。

## 要做
1. **清单** `tray = true`：声明这个软件支持托盘托管。从 aineo 启动时注入环境变量 `AINEO_TRAY=1`，软件看到它就不创建自己的托盘图标。外部启动的实例拿不到这个变量，照常显示自己的图标（文档写明）。
2. **core `tray` 模块**，纯逻辑：`menu(home) -> Vec<TrayApp>`。
   - 每个已登记的软件生成一项，包含名称、是否适配（tray=true）、运行状态。
   - 每项下面的条目依次是：启动/停止；每个开关做成勾选项，状态 mixed 时显示「部分开启」；bool 设置项做成勾选项；select 设置项做成单选子菜单；每个操作做成一个菜单项；最后是「打开详情」。
   - 未适配的软件：除「打开详情」和启动/停止以外，其余条目都标记为禁用，名称后加「（未适配）」。
   - 只有软件在运行，或它有开关、操作时，才列出来。
3. **收进溢出区**（只针对未适配的软件，每个软件一个开关，默认关闭）：
   - 打开时，把 `ExecutablePath` 匹配这个软件程序路径的 NotifyIconSettings 子键改成 `IsPromoted=0`，原值记到 `apps/<id>/tray.json`；关闭时按记录恢复。
   - 匹配时不分大小写，并展开上面三个 GUID 前缀。
   - 经 Host trait 调用 reg.exe，测试用假实现。
   - 卸载 aineo（teardown 的两种模式都算）时，先恢复所有记录。
4. **桌面托盘**（tauri `tray-icon` 已开）：
   - 一个托盘图标。左键打开主窗口；右键弹出菜单：每个软件一个子菜单（悬停展开），然后是分隔线、「打开 aineo」「退出」。
   - 菜单在鼠标移入图标时重建（`TrayIconEvent::Enter`），每次点击菜单项后也重建。点击直接调用 core 的 launch/stop/set_toggle/set_setting/run_action，失败时弹系统通知或 toast。
   - 关闭主窗口时只隐藏到托盘，不退出，由偏好 `close_to_tray` 控制，默认 true。
   - 偏好 `start_with_windows`，默认 false：写或删 `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` 下的 `aineo` 值，启动参数 `--tray`，带这个参数时不显示主窗口。
   - 设置页「托盘」分组：放这两个偏好。软件详情里给未适配、且有程序路径的软件加「收进托盘溢出区」开关。
5. **CLI/MCP**：
   - CLI：`aineo tray` 打印菜单模型；`aineo tray fold <id> on|off`。
   - MCP：`get_tray_menu`。
6. **文档**：`docs/integration.md` 加「托盘托管」一节，一句话写法：「清单写 `tray = true`，程序检测到环境变量 `AINEO_TRAY=1` 就不建托盘图标；托盘里要的功能用 `[[toggle]]`、`[[setting]]`、`[[action]]` 声明」。另外附 AutoHotkey、Python、C++/Qt 三种语言各一行判断示例。prompt 和 skill 同步更新。

## 不做
- 改别人软件的托盘图标本身（隐藏它的图标是软件自己的事）；Windows 10 的托盘偏好格式（只支持 Win11 的 NotifyIconSettings，读不到时开关灰掉并说明原因）。

## 场景清单
- 场景 1：已适配、有开关和操作的软件 → 菜单项依次为启动、开关勾选、操作、打开详情，全部可用 → `aineo_core::tray::tests::适配软件菜单完整`
- 场景 2：未适配、正在运行的软件 → 名称带「（未适配）」，开关和操作禁用，启动/停止和打开详情可用 → `aineo_core::tray::tests::未适配软件功能灰显`
- 场景 3：没有开关、没有操作、也没在运行的软件 → 不出现在菜单里 → `aineo_core::tray::tests::无功能且未运行不列出`
- 场景 4：toggle 状态为 mixed → 显示「部分开启」且不打勾；select 设置项 → 单选子菜单，当前值被选中 → `aineo_core::tray::tests::开关与单选状态`
- 场景 5：tray=true 的软件启动时注入 AINEO_TRAY=1，没写 tray 的不注入 → `aineo_core::tray::tests::托管软件注入环境变量`
- 场景 6：收进溢出区：路径带 Program Files GUID 前缀也能匹配、不分大小写 → IsPromoted 设为 0 并记录原值；关闭后恢复成 1；teardown 时恢复 → `aineo_core::tray::tests::收进溢出区并可恢复`
- 场景 7：没有 NotifyIconSettings 键（非 Win11）→ 返回「不支持」原因，不报错 → `aineo_core::tray::tests::非Win11不支持收起`
- 场景 8：偏好 close_to_tray 和 start_with_windows 的默认值与保存；start_with_windows 打开后写入 Run 值，关闭后删掉（假 Host）→ `aineo_core::prefs::tests::托盘偏好`
- 场景 9：CLI `aineo tray` 输出菜单模型 → `tests/cli.rs::打印托盘菜单`

## 决策
- 菜单在鼠标移入时重建，不常驻轮询：托盘菜单是原生静态菜单，移入时重建既能保证状态新鲜，又不占资源。
- 隐藏托盘图标由软件自己响应 AINEO_TRAY=1：aineo 不注入、不挂钩别人的进程，符合「不修改软件本身」的定位。

## 术语
| 术语 | 含义 | 代码里叫 | 别名/不要说 |
|---|---|---|---|
| 托盘托管 | 适配的软件从 aineo 启动时不建自己的托盘图标，功能放进 aineo 托盘菜单 | `tray = true` / `AINEO_TRAY` | 寄生 |
| 收进溢出区 | 把未适配软件的托盘图标移到 Windows 托盘的「^」溢出区 | `fold` | 隐藏图标 |
