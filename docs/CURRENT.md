# NeoFlow 当前进度

| 项 | 状态 | 说明 |
|---|---|---|
| 功能经验库 P4 | 侧栏直达、同源记录对照、复制给 Agent、复用反馈和安卓双图收录 | [经验与追溯](projects.md#功能经验库) · 已完成 Claude Code 到 Codex 的静态评估，移植与真机待验 |
| 工作流 | 本地可用 | [接手与管理](../ai/project.md) · neoflow dev 登记、占用、召回、工作树、续派、门禁、审查与合入。未接第三方模型转发 |
| 核心库 | registry、launch、github-install、register-naming、activity 已合入 | M1 完成；#001 已修 |
| 消息中心 | 单机器人、QQ 内发「帮助」看教程、Codex 与 CC Desk 会话按项目分类、运行中筛选和编号直发、专用 MCP、原生题号复核、脚本进度与通知、被动长测与故障核对 | [接入说明](messages.md) |
| 开发项目 | 首页看最近提交、查进度、填目标复制给 AI，支持排期看板、想法、关联画板、归档合并、工作流模板和本机进度 | [项目与资源](projects.md) |
| Git 总览 | 我的项目 → Git，按未提交、未推送、落后、无上游和异常筛选，展开查看文件 | `neoflow project git` 只读本地当前分支与上游记录 |
| 元工具中心 | 本机 Skill、环境、组件与模拟器自动发现，新建项目预选复用并生成 Codex 和 Claude 技能入口。内置开工和 13 个多端适配 Skill，项目详情可自检和补齐缺失入口 | 扫描命令 `neoflow project discover`，桌面与 CLI 共用根目录。设备需借用与归还 |
| 安卓工作台 | 选设备后左键拖动、滚轮翻页、右键点按或框选批注。实时模式下点设备输入框后可键入英文，中文用右侧输入框或 Ctrl+V 写入设备剪贴板并粘贴。支持复制和项目会话直发。点「固定改前画面」或从批注页选「用原图固定基准」，改后点「对比当前」拖动查看，切换项目或设备清空基准 | 需要 PATH 中的 adb。将 scrcpy 2.7 的 scrcpy-server 放在安装根目录 tools/scrcpy-2.7/，校验值见 android/stream.rs。缺少文件或 WebCodecs 时显示截图模式。直发用 Node.js 24 和 Codex 或 CC Desk，标注图保存在本机 android-feedback，发送内容包括本机图片路径。 |
| CLI | dev / project / message / list / info / register / uninstall / run / open / stop / install / update / check / mcp / version | 支持 --json |
| MCP | `neoflow mcp`（stdio），44 个工具，写操作记入 `activity.jsonl`；不经手 key、不开放不可逆操作 | 含 list_projects、borrow_device、release_device 和[四项功能经验工具](projects.md#功能经验库) |
| 桌面界面 | 方案 B「列表+常驻详情」、详情页可折叠分组、打开界面、深浅色、自绘标题栏、托盘中枢、API 连接、迁移、分类、项目文件夹、Agent 动态、发现页 | 单实例。「我的软件」底部可新建文件夹并批量收纳软件 |
| 待修 | 无 | 托盘刷新后的退出命令已修，见 #030 |
| 远端仓库 | NeosRain/NeoFlow（公开，HTTPS 推送） | 打 `v*` 标签由 `.github/workflows/release.yml` 自动发 Release |
| 软件目录 | NeosRain/aineo-catalog（HTTPS 推送；独立维护） | 首个条目 ripgrep，真机经目录安装成功 |
| 一行安装 | `install.ps1` + `neoflow setup` + `neoflow dev package` | v0.1.0 已发布，真机 `irm` 安装到临时目录通过 |
| aineo 链接 | `aineo://install/<ID>`、`aineo://open/<ID>`，桌面启动时自动登记 | 待真机点链接验收 |
| 配置方案 | `aineo profile export/preview/apply/undo/list`，桌面详情页「配置方案」，MCP 可套用（记动态、可撤回） | 待真机：桌面拖入 .aineo-profile、导出保存 |
| 更新检查 | 每天首次打开桌面查一次，列表徽标、托盘「有 N 个更新」；`aineo outdated`；`aineo self-update` | 待下个 Release 后真机验收自我更新 |
| 界面地址与分组 | 清单 `[ui]`、`group`、`process_args`，`aineo open <id>`，详情页和托盘的「打开界面」 | 待真机：装上新版后看桌面和托盘效果；现有软件的清单还没写这些字段 |
| 接入体检 | `aineo check [<ID>]`，只读检查清单，指出哪里要改 | 真机 10 个软件：1 个必须改，2 个只有建议，7 个没问题；4 个软件的设置已分组，1 个已补默认值 |
| 搜索设置项 | 「我的软件」搜索框同时搜软件、设置项和开关，右侧直接改；需重启的在软件名旁提示 | 待真机：装上新版后改一项设置、点一次重启 |
| 托盘菜单 | 托盘右键菜单按清单 `group` 收进二级子菜单（无分组则保持扁平，未分组项归「其他」），组名前按首项类型加符号；图标像素不变，悬停提示改显示「N 个运行中，M 个更新」 | 没适配的软件也能直接点开关、设置和操作。待真机：装上含 tray-unlock 的版本后右键点一项。待定：改了要重启的设置，托盘里没有提示 |
| 全局快捷键 | 桌面「快捷键」页（列表和键盘图）、`aineo hotkeys`：汇总、改键、查冲突、认占用者 | 真机已装，SnowShot、快捷键提示、Auto Dark Mode、MemReduct 已接入；9 个外部占用待对应软件退出一次后认出 |
