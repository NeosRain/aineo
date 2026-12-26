# aineo 接入规范

一句话适配可以直接告诉 AI「请读 `aineo guide`，给这个软件写清单，列出可改的设置、开关和操作，运行 `aineo check <id>`，改到没有『必须改』。」

新软件用 `aineo new 刷题助手`，进入 `apps/shuatizhushou/app/` 开发，编辑上一级的 `aineo.toml`。已有软件用 `aineo register <文件夹>`，再给清单追加需要的段。扩展段均可省略。只声明已核实且用户允许控制的文件和程序，避开凭据。

| 段 | 字段与约定 |
|---|---|
| 顶层 | `id` 等于软件文件夹名，`name` 为显示名。各新段的 ID 互不重复，用 1–64 位小写字母、数字、连字符。设置项、开关和操作都有 `label`，可加 `help`。 |
| 顶层可选字段 | `category` 填一个主分类，`tags` 填字符串数组，`homepage` 只填 HTTP 或 HTTPS 网址。用 `aineo categories` 查看名单，用户修改后保留用户选择。 |
| `[run]`、`[source]` | `program` 相对 `cwd` 或由 PATH 查找，`args` 逐项传参。自带本体用 `kind="copy"` 和 `cwd="app"`，原地登记用 `local` 和绝对路径。 |
| `[[config]]` | `path` 相对软件文件夹或为绝对路径。可用 `{dir}`、`{app}`、`%APPDATA%`、`%LOCALAPPDATA%`、`%USERPROFILE%`、`%PROGRAMDATA%`。按扩展名推断 `format`（json、toml、ini、yaml），`.yaml` 和 `.yml` 均推断为 `yaml`。`apply` 默认 restart，支持 hot。只写这一段即可编辑原文。 |
| `[[setting]]` | `config` 引用配置文件 ID。INI 的 `key` 写节.键，JSON/TOML/YAML 用点分路径，如 `items.0.name`。支持 bool、text、number、select、hotkey。下拉项必填 `options`，INI 布尔值默认 true/false，可指定 `true_value="1"`、`false_value="0"`。快捷键设置用 `hotkey_format` 指定文件写法（默认 `text`，可写 `portable-list` 仅限 JSON，或 `hotkeyf`），用 `enabled_by` 指向控制总开关的布尔设置项。可单项覆盖 `apply`。仅在核实软件缺省行为后填写 `default`，不确定就省略。缺少文件、缺键或值为 `null` 时，aineo 显示该默认值，查看时不会写入文件。YAML 只能改单文档中已有的键，值须为标量，避开锚点和别名；缺键时能显示默认值，但改不了。 |
| `[[hotkey]]` | 写死在软件里、aineo 改不了或不在配置文件里的全局快捷键。必填 `id`、`label`、`keys`，可选 `group`、`help`。`keys` 用标准按键组合写法，如 `"Ctrl+Shift+T"`。固定快捷键在总表中不可修改，仍参与冲突判断。 |
| `[[toggle]]` | `controls` 可组合。setting 引用布尔设置项。process 默认查找入口，用 `run.args` 识别。可用 `process` 指定程序，用字符串数组 `process_args` 指定识别参数，写了就按它核对，两者均支持路径变量。**共用解释器必须在对应的参数数组中写明脚本路径，或用 `-m` 加模块名**，以免误停其他软件。autostart 指定已有计划任务或 `{ run_key="名称" }`（HKCU Run）。打开时先启用自启再启动，关闭时先结束进程再停用自启。 |
| `[[action]]` | 仅运行一次。`program` 默认用入口，`args` 默认空，可用路径变量。超时 `timeout_secs` 默认 60 秒，标准输出、错误各限 64 KiB。 |

## 界面地址与分组

软件提供网页界面时，用可选的 `[ui]` 声明 `url`，只填带主机名且不含用户名或密码的 HTTP 或 HTTPS 网址。项目主页仍填 `homepage`。确认入口启动时会自行打开界面才写 `auto_open = true`，默认值为 `false`。服务已可连接时，「打开界面」始终直接打开网址。否则 aineo 只在未运行时启动入口，等待端口就绪，最多等 30 秒。

给相关的 `[[toggle]]`、`[[setting]]` 和 `[[action]]` 填相同的可选 `group`，详情页会把它们放进一张可折叠卡片。组名去掉首尾空白后不能为空。按开关、设置项、操作依次确定组名首次出现的顺序。常用操作可省略 `group`，直接放在详情页顶部。托盘不分组。

**布尔状态保存在配置文件里时，用 `[[setting]]` 和 `type = "bool"`**，避免拆成「启用」「暂停」两个操作。软件能立即读取改动时再加 `apply = "hot"`。只执行一次的任务用 `[[action]]`。

下面的完整清单假设 `app/collector.exe` 提供本机网页，监视 `config/prefs.json` 中的 `feed.enabled`，并支持单次同步参数。示例软件未设置 `feed.enabled` 时会开启采集。

```toml
id = "collector"
name = "采集助手"
homepage = "https://example.org/collector"

[run]
program = "collector.exe"
cwd = "app"

[source]
kind = "copy"

[ui]
url = "http://127.0.0.1:18764/"
auto_open = false

[[config]]
id = "prefs"
path = "config/prefs.json"

[[toggle]]
id = "worker"
label = "后台采集"
controls = ["process"]
group = "采集来源"

[[setting]]
id = "feed"
label = "采集订阅源"
config = "prefs"
key = "feed.enabled"
type = "bool"
default = true
apply = "hot"
group = "采集来源"

[[action]]
id = "sync"
label = "立即同步"
help = "检查订阅源中的新内容"
args = ["--sync"]
group = "采集来源"
```

用 `aineo info collector --json` 核对 `ui`，用 `aineo settings collector --json` 核对各项的 `group`（未填写时为 `null`）。确认允许启动软件后，用 `aineo open collector` 验证界面地址。

## 全局快捷键

只声明在软件窗口之外也生效的全局快捷键。设置项用 `type = "hotkey"` 声明，接口中的值统一为标准文本数组，如 `["Ctrl+Alt+K", "F9"]`，空数组是没设。

- `hotkey_format = "text"`（默认）：配置文件里是一个文本，如 `"Ctrl+Alt+K"`，空字符串是没设。
- `hotkey_format = "portable-list"`：仅 JSON 配置可用，文件里是 `[{"portable":"F3"}]`，可有多组，空列表是没设；改写时保留列表项中不认识的字段。
- `hotkey_format = "hotkeyf"`：文件里是 Win32 `HOTKEYF` 数字，低字节为虚拟键码，高字节为修饰键（Shift 1、Ctrl 2、Alt 4）；不支持 Win 键，`0` 是没设。

`text` 和 `hotkeyf` 最多一组。读不懂的原值会报告「读不出」，不会当成没设，也不会被自动改写。软件另有总开关时，用 `enabled_by = "<布尔设置项 id>"` 指定；总开关关闭时快捷键标为未启用，不算冲突。写死在软件里、aineo 改不了的快捷键用 `[[hotkey]]` 声明，含 `id`、`label`、`keys` 和可选 `group`、`help`、`enabled_by`。

```toml
id = "snapper"
name = "截图工具"
[run]
program = "snapper.exe"
cwd = "app"
[source]
kind = "copy"

[[config]]
id = "prefs"
path = "%APPDATA%/Snapper/config.json"

[[setting]]
id = "hotkeys-enabled"
label = "启用快捷键"
config = "prefs"
key = "hotkeys.enabled"
type = "bool"

[[setting]]
id = "capture"
label = "截图"
help = "任何窗口按都生效"
config = "prefs"
key = "hotkeys.capture"
type = "hotkey"
hotkey_format = "text"
enabled_by = "hotkeys-enabled"

[[hotkey]]
id = "pin"
label = "窗口置顶"
keys = "Ctrl+Shift+T"
```

用 `aineo hotkeys [--json]` 查看全部快捷键和冲突，冲突项排在前面。用 `aineo set <id> <设置项> "Ctrl+Alt+K"` 修改，多组用逗号分隔，空字符串清空。组合本身含逗号键时写 `Comma`。软件内部才有效的快捷键不会冲突，无需声明。

### 占用者识别

aineo 会逐个试注册按键组合并立即释放，探测是否已被占用，再结合进程表推断占用者，结果记在根目录 `hotkeys.json`（原子写入）。桌面启动后会在后台每 2 秒查看进程表，有软件启停时及之后 10 秒内扫描，平时每 30 秒扫一次；出错只写日志，不影响其他功能。`hotkeys.json` 损坏时会提示并重新开始。

- 能认出：软件退出且它占用的组合同时或提前几秒释放时，这段时间里退出、且在该组合首次被看到占用前就在运行或同期启动的软件是候选，只有一个就是确定的占用者。组合新变为占用时，此前 15 秒内启动且仍在运行的软件标为「可能」；认定过的软件重新打开并再次占用，仍算确定。多次观察取交集缩小范围，交集为空以最新一次为准；同一程序的多个进程算一个软件。占用者是运行中的 aineo 软件时显示软件名。组合仍被占用且记录中的软件仍在运行时，打开 aineo 后会沿用记录的结果。
- 认不出：aineo 启动前就在运行的外部软件，要等它退出一次才认得出；没有进程退出、组合却释放（软件自己改了快捷键）时不推断；多个软件同时退出时只列出候选；记录中的软件没运行而组合仍被占用时视为换了人，回到未知。Windows 目录下的程序不作候选，共用解释器（如 `python.exe`）可能只显示解释器名。
- 总表只列出未被运行中的 aineo 软件声明并启用的外部占用；每行的 `multiple` 表示这个功能能否设多组；外部占用行的 `candidates` 给出候选软件名，`certain` 表示是否确定，未知时为空数组和 `false`。Windows 保留的组合（含 Win 键的全部、单独的 F12、Alt+Tab 系列、Alt+Esc、Alt+F4、Alt+空格、Ctrl+Esc、Ctrl+Shift+Esc、Ctrl+Alt+Del）不列入总表，`check` 时提示「Windows 保留」；把快捷键改成 Windows 保留组合仍允许保存，由界面提醒。

## 配置方案

用稳定的设置项 ID 分享配置。数字项可用 `min`、`max` 声明套用时的闭区间。只有 `controls = ["setting"]` 的配置型开关可以分享。只将适合公开的值声明为设置项，勿把凭据或 API 连接映射为设置项。导出只选有值的标量和配置型开关，不读取凭据管理器或 API 连接。分享前检查文本是否含个人信息。

用 `aineo profile export <id> -o my.aineo-profile` 生成 TOML。预览按项返回 `change`、`same` 或 `skip`。未知 ID、类型错误、非法选项及越界值跳过并说明原因。开关与对应设置项冲突时以合法设置项为准。同一文件的改动共用一份备份。

MCP 用 `list_profiles(id)` 查看推荐方案。调用 `preview_profile` 时传入 `id`，再从 `profile_text`（TOML 原文）与 `catalog_file`（列表中的完整 `file`）选一个。核对目标和改动，确认后用相同参数调用 `apply_profile`。若 `needs_restart` 为真，提醒用户重启软件。用 `undo_profile(id)` 撤回最近一次套用。套用和撤回的动态都带客户端名。

## 托盘托管

所有列在托盘菜单里的软件都能直接使用清单声明的开关、布尔和单选设置、操作。需要接管自启的开关仍会打开主窗口，请用户确认。

`tray = true` 只决定软件从 aineo 启动时是否让出自己的托盘图标。程序检测到环境变量 `AINEO_TRAY=1` 时就不建自己的图标。

把 `tray = true` 放在第一个表头之前，仅在软件已实现判断时启用。省略时默认关闭。aineo 仅为自己启动的这个软件进程设置变量，外部双击或系统自启的实例拿不到这次注入，照常显示自己的图标。避免把 API 变量重命名为 `AINEO_TRAY`。

- AutoHotkey v2 可在启动时写 `A_IconHidden := EnvGet("AINEO_TRAY") = "1"`。
- Python 导入 os 后用 `if os.getenv("AINEO_TRAY") != "1": create_tray_icon()`。
- C++/Qt 用 `if (qgetenv("AINEO_TRAY") != "1") trayIcon.show();`。

用 `aineo tray` 或 MCP 的 `get_tray_menu` 查看菜单。运行中或声明了界面地址、开关、操作的软件会列出。布尔设置项显示为勾选项，select 显示为单选子菜单。每个软件都可以启动或停止，也可以打开详情。声明了界面地址时，第一项「打开界面」也可用。

Windows 11 上，未适配软件可在详情页选择「收进托盘溢出区」，默认关闭。经用户同意后也可用 `aineo tray fold <id> on` 开启，`aineo tray fold <id> off` 恢复。需要 Windows 已为入口程序记录托盘图标偏好。原值保存在 `apps/<id>/tray.json`，卸载 aineo 时两种模式都会先恢复。

## 接入 API 连接

在 aineo.toml 加 `[api]`，软件读 `AINEO_API_BASE`/`AINEO_API_KEY`/`AINEO_API_MODEL` 即可。

只给需要 API 且可信的软件添加这一段。已有软件使用其他变量名时，按它的文档改名即可，无需修改软件。以下各项均可省略。

```
[api]
kinds = ["openai"]
base_env = "OPENAI_BASE_URL"
key_env = "OPENAI_API_KEY"
model_env = "OPENAI_MODEL"
```

`kinds` 可选 `openai`、`anthropic`、`other`，省略时接受所有类型。连接没有模型时不设置模型变量。旧清单省略 `[api]` 时不注入。后台启动且实际注入 key 时，aineo 不记录软件的标准输出和标准错误，避免凭据进入日志或 MCP。前台运行时软件仍直接输出到终端。请勿在软件中打印或记录环境变量和请求头。

在设置页添加 API 连接并设为默认，或用 `aineo api default <连接ID>`。软件详情页和 `aineo api use <软件ID> <连接ID|default|none>` 可单独指定、跟随默认或停用。连接选择保存在根目录的 `connections.toml`，key 单独存入 Windows 凭据管理器。请在密码框填写，或由本人通过标准输入向 `aineo api key <连接ID>` 提供一行，切勿放在命令行参数里。

从 aineo 启动时才会向子进程注入。没有可用连接、缺少 key 或默认连接类型不匹配时，软件照常启动。外部双击或系统自启拿不到这次注入，软件可在本机调用 `aineo api get <软件ID> --json` 并直接从标准输出管道读取 `base_url`、`model`、`key`。没有可用连接时返回 `null`。结果含明文凭据，勿写文件、记日志或交给 Agent。

## 迁移

顶层可写 `migrate = false` 禁止迁移，放在第一个表头之前。省略时，只有未运行、未列入 Windows 卸载列表的原地登记软件可以迁移。迁移记录和 `migrated_from` 由 aineo 管理，不要手填。

每个需要随软件重新登记的可信 COM 组件写一段 `[[com]]`，`dll` 是软件本体内的相对路径，不能含上级目录。迁移和还原都会请求管理员权限并调用 regsvr32。旧清单可以省略这两个字段。

用 `aineo migrate <id> --dry-run` 核对整个原文件夹、快捷方式和自启项，再执行 `aineo migrate <id>`。确认原件可以删除后才执行 `aineo migrate <id> --remove-old`。用 `aineo restore-migration <id>` 放回原处。原件与副本都有修改时，请先核对并合并数据。

旧文件夹已删除时，还原会把当前本体和其中的配置复制回记录中的原位置。若原位置需要管理员权限，复制、公共快捷方式、最高权限计划任务和组件登记会合并到一次提权中，请本人在桌面或 CLI 确认。若原位置已重新出现同名目录，还原会停止，保留两边的数据。

## 平板摄像头

```toml
id = "tabletcam"
name = "平板摄像头"
category = "硬件"
tags = ["视频", "摄像头"]
[run]
program = "C:/Program Files/TabletCam/tabletcam.exe"
cwd = "C:/Program Files/TabletCam"
[source]
kind = "local"
path = "C:/Program Files/TabletCam"

[[com]]
dll = "tabletcam_vcam.dll"

[[config]]
id = "ui"
path = "%APPDATA%/TabletCam/ui.ini"
format = "ini"
apply = "restart"

[[config]]
id = "presets"
path = "%APPDATA%/TabletCam/presets.json"

[[setting]]
id = "connection-mode"
label = "连接方式"
help = "无线连接需先在平板上开启无线调试"
config = "ui"
key = "connection.mode"
type = "select"
options = [{ value = "wired", label = "有线" }, { value = "wireless", label = "无线" }]

[[action]]
id = "open-logs"
label = "打开日志文件夹"
program = "explorer.exe"
args = ["%LOCALAPPDATA%/TabletCam/logs"]
timeout_secs = 60
```

用 `aineo set tabletcam connection-mode wired` 修改。写前自动备份，默认每个文件保留 10 份，可用 `aineo prefs --backup-keep 3` 调整。用 `aineo backups tabletcam ui` 查备份名，再用 `aineo restore tabletcam ui <备份名>` 还原。看到 `needs_restart=true` 时自行重启。

## 双击任务栏隐藏

将示例中的程序路径、工作目录、来源和计划任务名换成本机实际值。

```toml
id = "toggletaskbar"
name = "双击任务栏隐藏"
[run]
program = "C:/Tools/AutoHotkey/ToggleTaskbar.exe"
cwd = "C:/Tools/AutoHotkey"
[source]
kind = "local"
path = "C:/Tools/AutoHotkey"

[[toggle]]
id = "enabled"
label = "双击任务栏切换自动隐藏"
controls = ["process", "autostart"]
autostart = { schtask = "AutoHideTaskbarToggle" }
```

`aineo toggle toggletaskbar enabled off` 会同时停止进程和自启。Agent 先用 `get_settings` 核对开关、各部分状态和错误，再用 `set_toggle`。混合状态为 `mixed`。

### 接管自启

普通权限下修改最高权限计划任务时，开关先返回「接管自启」提示，进程保持原状。请本人点击开关下的「接管自启」，或执行 `aineo toggle toggletaskbar enabled --takeover` 并确认一次 UAC。MCP 不发起提权。拒绝授权会保留原任务和清单。

接管保留触发器、运行级别和原有开关状态。清单改为 `autostart = { aineo = "toggletaskbar" }`，下次登录由 `\aineo\toggletaskbar` 调用根目录的 `aineo.exe autostart toggletaskbar`。登录时按软件文件夹内 `autostart.json` 的 `enabled` 决定是否后台启动。任务不存在或已停用时，开关状态中会显示错误。

接管的是最高权限任务时，桌面、托盘、CLI 和 MCP 都通过这个任务后台启停软件，沿用接管时的授权。前台运行（`--wait`）和普通权限软件仍直接执行。

- 点「停止」只停这一次。自启仍开启时，下次登录会再启动。手动「启动」也保留原来的自启设置。
- 示例中的开关同时控制进程和自启。关闭时先停止指定进程，再关自启。停止失败会返回任务侧错误，自启保持原状。打开时先开自启，若启动失败会回退本次自启改动。
- 任务按清单重新识别进程。普通权限读不到主程序命令行时，开关可用与候选进程编号和启动时间相符的运行记录识别主程序。

一次性请求放在软件的 `logs/` 下，只带编号、时间、启停动作和可选的开关 ID。同一软件一次处理一个请求。调用方等待同编号结果最多 15 秒，触发失败或超时会清理请求和结果。登录时遇到超过 30 秒的残留请求，任务会删除它并照常按自启设置处理。

迁移已接管的软件会复用该任务。还原迁移或 `aineo teardown --restore` 会按保存的 XML 恢复旧任务，并删除对应的 aineo 任务。还原最高权限任务也需要本人确认。

**安全提示**　最高权限任务会运行根目录的程序，软件也继承该权限。请确保根目录、清单和入口程序仅由可信用户写入，避免放到多人共享的可写目录。

## 体检

写好或修改清单后，运行 `aineo check <id>`。省略 ID 会检查全部软件，并按软件汇总。加 `--json` 可让 AI 按 `at` 定位声明，读 `problem` 和 `fix` 了解原因和改法。体检只读，不会启动软件、查询进程、联网探测界面或自动改文件。

- **必须改**（`must`）表示可能出错或误停其他软件。先按行号修正清单，再核对工作目录、程序路径和计划任务名。共用解释器时，在 `run.args` 或开关的 `process_args` 中单独写出脚本路径，或用 `-m` 加模块名，例如 `["-m", "tools.a"]`。提示脚本文件不存在时，从 `run.cwd` 核对相对路径。配置文件读不出时检查路径、编码和格式，设置值不符时核对类型、范围和选项。
- **建议改**（`should`）表示需要核实或可以改进。配置文件或键可能要等软件首次保存才生成。确认路径后再查，避免为了消除提示写入猜测的值。补齐简介、主分类和界面地址，给较多的设置项分组。若文本设置确实存放凭据，移除对应的设置项声明。名字像快捷键且值是按键组合的文本设置项，会建议改为 `type = "hotkey"`。

有「必须改」时退出码为 1。只有建议或没有发现问题时退出码为 0。修改后再运行一次体检，确认没有「必须改」。
