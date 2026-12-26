# 当前进度

| 项 | 状态 | 说明 |
|---|---|---|
| 工作流 | 可用 | `cargo xtask gate/worktree/dispatch/status/land`；`--resume` 可接续中断的会话；DeepSeek 接力、换号续跑暂未接 |
| 核心库 | registry、launch、github-install、register-naming、activity 已合入 | M1 完成；#001 已修 |
| CLI | list / info / register / uninstall / run / open / stop / install / update / check / mcp / version | 支持 --json |
| MCP | `aineo mcp`（stdio），37 个工具，写操作记入 `activity.jsonl`；不经手 key、不开放不可逆操作 | 四批全部合入 |
| 桌面界面 | 方案 B「列表+常驻详情」、详情页可折叠分组、打开界面、深浅色、自绘标题栏、托盘中枢、API 连接、迁移、分类、Agent 动态、发现页 | 单实例 |
| 待修 | #019 | 桌面开着时每 3 秒刷新状态，约占单核 6%–10%；其余已修，#020 待真机验收 |
| 待真机验收 | #020 | 装新版后：右键打开托盘菜单，停在主菜单和二级菜单各 10 秒，不应消失；停 3 秒后点一项，应照常执行 |
| 远端仓库 | NeosRain/aineo（公开，HTTPS 推送） | 打 `v*` 标签由 `.github/workflows/release.yml` 自动发 Release |
| 软件目录 | NeosRain/aineo-catalog（HTTPS 推送；设备 ~/.ssh/config 有 BOM，SSH 推不了） | 首个条目 ripgrep，真机经目录安装成功 |
| 一行安装 | `install.ps1` + `aineo setup` + `cargo xtask package` | v0.1.0 已发布，真机 `irm` 安装到临时目录通过 |
| aineo 链接 | `aineo://install/<ID>`、`aineo://open/<ID>`，桌面启动时自动登记 | 待真机点链接验收 |
| 配置方案 | `aineo profile export/preview/apply/undo/list`，桌面详情页「配置方案」，MCP 可套用（记动态、可撤回） | 待真机：桌面拖入 .aineo-profile、导出保存 |
| 更新检查 | 每天首次打开桌面查一次，列表徽标、托盘「有 N 个更新」；`aineo outdated`；`aineo self-update` | 待下个 Release 后真机验收自我更新 |
| 界面地址与分组 | 清单 `[ui]`、`group`、`process_args`，`aineo open <id>`，详情页和托盘的「打开界面」 | 待真机：装上新版后看桌面和托盘效果；现有软件的清单还没写这些字段 |
| 接入体检 | `aineo check [<ID>]`，只读检查清单，指出哪里要改 | 真机 10 个软件：1 个必须改，2 个只有建议，7 个没问题；4 个软件的设置已分组，1 个已补默认值 |
| 搜索设置项 | 「我的软件」搜索框同时搜软件、设置项和开关，右侧直接改；需重启的在软件名旁提示 | 待真机：装上新版后改一项设置、点一次重启 |
| 托盘菜单 | 托盘右键菜单按清单 `group` 收进二级子菜单（无分组则保持扁平，未分组项归「其他」），组名前按首项类型加符号；图标像素不变，悬停提示改显示「N 个运行中，M 个更新」 | 没适配的软件也能直接点开关、设置和操作。待真机：装上含 tray-unlock 的版本后右键点一项。待定：改了要重启的设置，托盘里没有提示 |
| 全局快捷键 | 桌面「快捷键」页（列表和键盘图）、`aineo hotkeys`：汇总、改键、查冲突、认占用者 | 真机已装，SnowShot、快捷键提示、Auto Dark Mode、MemReduct 已接入；9 个外部占用待对应软件退出一次后认出 |
