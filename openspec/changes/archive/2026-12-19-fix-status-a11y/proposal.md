# fix-status-a11y：外部启动的进程也算「运行中」（#004）+ 图标按钮补可访问名称（#005）

用户已批准，直接开工。上两单把开关的系统操作放进 Host trait、测试全用假实现，结构很干净——这单就在那个基础上补，不另起炉灶。

## 背景（已核实的事实）
- #004：`launch::try_status` 只认 aineo 启动时写的 `logs/run.json`。真机上平板摄像头（开始菜单启动的 `C:\Program Files\TabletCam\tabletcam.exe`）在跑，aineo 显示「未运行」、停止按钮不可用。`settings::set` 的 `needs_restart` 只在 run.json 或「进程类开关」找到进程时为真，所以没写进程开关的软件改重启项不会提示。`toggle::system::SystemHost::processes(exe)` 已能按 exe 路径找进程。
- #005：`apps/desktop/src/App.tsx` 导航按钮（约 136 行）、视图切换按钮（约 150 行）、`Detail.tsx` 关闭（85 行）、更多（99 行）、`RunButton`（35 行，非 full 时只有图标）只有 `title` 没有 `aria-label`，UI 自动化按名字找不到「设置」「关闭」。

## 要做
1. core：新增公开的运行状态查询，在 run.json 没有记录时，按 `run.program`（解析成绝对路径，原地登记相对 source 目录、拷贝登记相对软件文件夹，和 launch 用的同一规则）用 Host 找外部进程；`RunState` 增加区分：`Running { pid, started_at, external: bool }`（aineo 启动的 external=false）。`launch::status/try_status` 对外签名不变的前提下走真实 Host；需要可测的入口接受 `&dyn Host`。
2. `launch::stop`：没有 run.json 但找到外部进程时也能停：结束进程（taskkill /T /F）；被拒返回「需要管理员权限：…」。
3. `settings::set` 的 `needs_restart` 改为用第 1 条的状态判断（不再只看进程开关）。
4. `run.program` 是 `explorer.exe`、`cmd.exe` 这类系统通用程序时（位于 `%SystemRoot%` 下），不做外部进程匹配，避免把系统进程当成软件在跑。
5. CLI `list`/`info`、MCP `list_apps`/`get_app`、桌面 `list`/`detail` 的运行状态都走新查询；JSON 输出增加 `external` 字段。
6. 桌面：上面列出的图标按钮全部加 `aria-label`（文案走 i18n，和 title 同一个 key）；外部启动的软件在状态旁显示「（外部启动）」。

## 不做
- 不改开关、设置项的其它行为；不做迁移/分类（第二批）。

## 场景清单
- 场景 1：软件没由 aineo 启动，但它的程序正在运行 → 状态为运行中且 external=true → `aineo_core::launch::tests::外部启动的进程算运行中`
- 场景 2：aineo 启动的照旧 external=false；两者都没有 → 未运行 → `aineo_core::launch::tests::aineo启动的进程不算外部`
- 场景 3：入口是系统目录下的通用程序 → 不按外部进程匹配，显示未运行 → `aineo_core::launch::tests::系统通用程序不做外部匹配`
- 场景 4：停止外部启动的进程 → 结束成功；被拒 → 「需要管理员权限」 → `aineo_core::launch::tests::停止外部进程`、`aineo_core::launch::tests::停止外部进程被拒提示需要管理员`
- 场景 5：软件没写进程开关，外部在跑，改 restart 设置项 → needs_restart=true → `aineo_core::settings::tests::外部运行时改重启项提示重启`
- 场景 6：`aineo list --json` 带 external 字段 → `tests/cli.rs::列表输出外部启动标记`
- 场景 7：导航、视图切换、关闭、更多、仅图标的启动按钮都有可访问名称 → `src/model` 或组件测试「图标按钮都有aria-label」（vitest + 渲染后按 role/name 查询，不扫源码字符串）

## 验收
- 场景测试全绿 + `cargo xtask gate`；主会话真机：开着平板摄像头时 aineo 显示运行中（外部启动），UI 自动化能按名字找到「设置」。
