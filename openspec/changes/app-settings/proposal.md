# app-settings：清单扩展——设置项、开关、操作、配置备份，CLI/MCP 可调，`aineo new` 一出生就适配

用户已批准，直接开工。上一单 fix-paths-assets 把资产挑选拆成按词匹配、测试覆盖到 msvc/gnu 优先级，干净利落——这单照这个标准来。

## 背景（已核实的事实）
- aineo 定位升级为「宿主」：软件在清单里声明自己的设置项、开关、操作，aineo 就能在一处改所有软件的设置、直接调用功能；不写这些段的软件照旧只能启动和管理。人（GUI/CLI）和 Agent（MCP）走同一套 core 逻辑。本单只做 core + CLI + MCP + 接入规范；界面下一单（desktop-settings）。
- 两个真实接入对象（用来写接入规范的示例，测试里不要碰它们的真实文件）：
  - 平板摄像头：`C:\Program Files\TabletCam\tabletcam.exe`，配置 `%APPDATA%\TabletCam\ui.ini`（Qt 风格 INI，如 `[connection] mode=wired`）和 `%APPDATA%\TabletCam\presets.json`。
  - 双击任务栏隐藏：`C:\Users\neos\Documents\AutoHotkey\ToggleTaskbar.exe`，没有配置文件；靠计划任务 `AutoHideTaskbarToggle`（登录时、最高权限）自启。已实测：普通权限 `schtasks /Change /TN … /ENABLE` 成功；进程以管理员身份运行，普通权限 taskkill 会被拒，此时用 `schtasks /End /TN …` 结束。
- `launch::status` 只认 aineo 自己启动的进程（`logs/run.json`）；「开关：进程」需要另外按 exe 路径（取不到路径时按进程名）找外部启动的进程。

## 要做（清单格式见 design.md，以 design.md 为准）
1. `aineo-core::manifest`：新增可选段 `[[config]]`、`[[setting]]`、`[[toggle]]`、`[[action]]`；旧清单不写这些段照常解析。解析时校验引用（setting 指向存在的 config、toggle 的 setting 必须是 bool、id 唯一等），错误用中文。
2. 新模块（core）：`prefs`（aineo 自己的偏好 `<根目录>/settings.toml`，现有 `backup_keep`，默认 10）、`settings`（列出/读/写设置项、读写配置原文）、`backup`（备份、列出、还原、按份数清理）、`toggle`（三种控制：setting / process / autostart，可组合）、`action`（带参数跑一次程序，收集输出，有超时）、`scaffold`（`new_app`）、`guide`（接入规范原文，`include_str!` 自 `docs/integration.md`）。每次改设置/还原/拨开关/执行操作都写一条 activity 记录。
3. 写配置前一律先备份，写入用「临时文件 + 改名」；原文写入前先按格式解析，解析不过就拒绝、原文件不动。JSON 保持键顺序，TOML 保留注释和格式。
4. 改完返回 `needs_restart`：该项 `apply = "restart"` 且软件正在运行（aineo 启动的或开关能找到的进程）时为 true；`hot` 永远 false。aineo 不自动重启。
5. 系统操作（找进程、结束进程、计划任务启停/运行/结束、HKCU Run 键）放在一个 trait 后面，真实实现调用 `schtasks.exe`、`reg.exe`、`taskkill.exe`、sysinfo；测试用假实现。结束进程被拒且有计划任务时改用结束计划任务；仍不行返回中文错误「需要管理员权限：…」。
6. CLI：`aineo settings <id> [--json]`、`aineo set <id> <设置项> <值>`、`aineo toggle <id> <开关> on|off`、`aineo action <id> <操作>`、`aineo config <id> <配置文件> [--write <文件>]`、`aineo backups <id> <配置文件>`、`aineo restore <id> <配置文件> <备份名>`、`aineo new <名字>`、`aineo guide`、`aineo prefs [--backup-keep N]`。
7. MCP 新工具：`get_settings`、`set_setting`、`read_config`、`write_config`、`list_backups`、`restore_backup`、`set_toggle`、`run_action`、`create_app`、`get_integration_guide`；工具描述写清楚给 Agent 看（例：「关掉某个功能」先 get_settings 找开关再 set_toggle）。
8. 接入规范 `docs/integration.md`：给 AI 和作者看，一屏能看懂；含完整示例清单（平板摄像头 + 双击隐藏两份）、字段表、「一句话适配」用法。另写 `integrations/prompt.md`（贴给任意 AI 的通用提示词）和 `integrations/skills/aineo-integrate/SKILL.md`（Claude Code / Codex skill：开发新工具时自带清单）。更新 `docs/manifest.md` 指向它，并顺手改掉资产挑选那段过时说明（现在按词匹配架构/平台/工具链，见 install/release.rs）。
9. `aineo new <名字>`：按现有 `registration_id` 规则生成 ID，建 `apps/<id>/`（`aineo.toml` 模板带注释示例段、`app/`、`config/`、`logs/`、`AINEO.md` = 接入规范原文），AI 在 `app/` 里开发即可；ID 已存在则报错不覆盖。

## 不做
- 界面（下一单）；迁移、主分类、接管自启、卸载还原（第二批）；API 连接/凭据/secret 类型（第三批）；托盘收纳（第四批）；常驻进程收命令（以后）。
- 不改用户真实的配置文件、计划任务、注册表——测试全部在临时目录 + 假系统实现里跑。
- 不手写 JSON/TOML/INI 解析器；不加清单之外的依赖。

## 场景清单
- 场景 1：开关同时控制进程和自启（计划任务），关掉 → 进程被结束、计划任务停用；打开 → 计划任务启用并运行 → `aineo_core::toggle::tests::关开关时结束进程并停用计划任务`、`aineo_core::toggle::tests::开开关时启用并运行计划任务`
- 场景 1b：进程以管理员身份运行、直接结束被拒，有计划任务 → 改用结束计划任务成功；没有计划任务 → 返回「需要管理员权限」 → `aineo_core::toggle::tests::结束进程被拒时改结束计划任务`、`aineo_core::toggle::tests::无计划任务时提示需要管理员权限`
- 场景 1c：只控制配置项的开关，状态等于那个布尔设置的值，拨动即改配置（先备份） → `aineo_core::toggle::tests::配置项开关读写布尔设置`
- 场景 2：Agent 通过 MCP 先 get_settings 再 set_toggle 关掉、再打开 → `aineo_cli` 的 `tests/mcp.rs::通过mcp查看设置并拨开关`（MCP 测试用临时根目录里的开关类型为 setting 的软件，不碰真实系统）
- 场景 3：改 INI 里一个下拉设置，原文件先备份、只改那一项，其他节和键原样保留；还原到某份备份后内容回到当时 → `aineo_core::settings::tests::改ini设置先备份且只改这一项`、`aineo_core::backup::tests::还原到指定备份`
- 场景 3b：JSON 设置按点路径（含数组下标）改值，键顺序不变；TOML 改值后注释还在 → `aineo_core::settings::tests::改json嵌套值保持键顺序`、`aineo_core::settings::tests::改toml保留注释`
- 场景 3c：值不合类型或不在选项里 → 拒绝，文件不动 → `aineo_core::settings::tests::非法值被拒绝且文件不变`
- 场景 4：只声明了配置文件、没写设置项 → 能读原文、写原文（先备份）；写入内容格式错误 → 拒绝、原文件不动 → `aineo_core::settings::tests::写入格式错误的原文被拒绝`、`aineo_core::settings::tests::没有设置项时可读写原文`
- 场景 4b：旧清单（没有新段）照常解析，settings 返回空 → `aineo_core::manifest::tests::旧清单没有新段照常解析`；引用不存在的配置文件 → 中文报错 → `aineo_core::manifest::tests::设置项引用不存在的配置文件时报错`
- 场景 5：改 `restart` 项且软件在运行 → needs_restart=true；软件没运行或 `hot` 项 → false → `aineo_core::settings::tests::重启项在运行时提示需要重启`
- 场景 6：执行操作 → 返回退出码和输出；超时 → 结束进程并报超时 → `aineo_core::action::tests::执行操作返回退出码和输出`、`aineo_core::action::tests::操作超时被结束`
- 场景 7：备份份数设为 3，连改 5 次 → 只剩最新 3 份；偏好文件不存在时默认 10 → `aineo_core::backup::tests::超出份数删除最旧备份`、`aineo_core::prefs::tests::没有偏好文件时默认保留10份`
- 场景 8：`aineo new 刷题助手` → 生成 `apps/shuatizhushou/`，清单能被 scan 认出、含 AINEO.md；重名报错不覆盖 → `aineo_core::scaffold::tests::新建软件生成可识别的文件夹`、`aineo_core::scaffold::tests::重名不覆盖`
- 场景 9：接入规范里的每份示例清单都能被解析通过（从 `docs/integration.md` 的 toml 代码块取出解析） → `aineo_core::guide::tests::接入规范示例清单都能解析`
- 场景 10：CLI `aineo set` / `aineo toggle` / `aineo new` 端到端 → `aineo_cli` 的 `tests/cli.rs::命令行改设置和新建软件`

## 依赖（主会话已加进 Cargo.toml）
- `toml_edit`：改 TOML 配置文件时保留注释和格式。
- `rust-ini`（crate 名 `ini`）：读写 INI 配置文件。
- `serde_json` 打开 `preserve_order`：改 JSON 时保持键顺序。

## 决策
- 适配不改软件本身：设置项/开关/操作全部写在 aineo 清单里，第三方也能替别人的软件写；不写就只有启动管理。理由：门槛最低，作者不配合也能接。
- 改设置直接读写软件自己的配置文件（不由 aineo 另存一份），写前必备份、份数可设（默认 10）。理由：软件离开 aineo 也照常用。
- 「功能」= 带参数跑一次程序；常驻进程收命令以后再加。
- 开关三种控制（配置项 / 进程 / 开机自启）可组合；需要管理员的进程优先走它的计划任务，不弹 UAC。

## 术语
| 术语 | 含义 | 代码里叫 | 别名/不要说 |
|---|---|---|---|
| 设置项 | 清单里声明的、软件配置文件中的一项，可在 aineo 里直接改 | `Setting` | 配置项 |
| 配置文件 | 清单 `[[config]]` 声明的软件自己的配置文件（json/toml/ini） | `ConfigFile` | — |
| 开关 | 一键打开/关闭某功能，控制配置项、进程、开机自启之一或组合 | `Toggle` | — |
| 操作 | 清单里声明的、带参数跑一次程序的功能，界面是按钮，Agent 可调用 | `Action` | 功能按钮 |
| 配置备份 | 改配置文件前自动留的副本，可还原，份数可设 | `Backup` | — |
| 接入规范 | 教 AI 或作者给软件写清单的文档（docs/integration.md） | `guide` | 插件接口、SDK |
| 偏好 | aineo 自己的设置（备份份数等），存 `<根目录>/settings.toml` | `Prefs` | — |
