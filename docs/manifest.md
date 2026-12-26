# 软件清单 `aineo.toml`

软件文件夹是根目录下的 `apps/<id>/`。放入合法的 `aineo.toml` 即完成登记。根目录由 `AINEO_HOME` 指定，未设置时使用 aineo 可执行文件所在的文件夹。

可选的 `[[config]]`、`[[setting]]`、`[[toggle]]`、`[[action]]` 和 `[[hotkey]]` 见[接入规范](integration.md)。旧清单无需增加这些段。用 `aineo new <名字>` 生成带注释的模板和 AINEO.md，用 `aineo guide` 查看规范。写好清单后运行 `aineo check <id>`，按[体检](integration.md#体检)提示核对和修改。

可选顶层字段 `tray` 默认为 `false`。支持[托盘托管](integration.md#托盘托管)的软件可声明 `tray = true`，由软件自行响应 `AINEO_TRAY=1`。

## 原地登记

`aineo register <路径>` 默认只创建清单。下面是 `apps/hotkeyhint/aineo.toml` 的 Windows 示例，TOML 单引号字符串里的反斜杠按原样读取。

```toml
id = "hotkeyhint"
name = "HotkeyHint"
version = ""
description = ""
category = "系统工具"
tags = ["键盘", "快捷键"]
homepage = "https://example.org/hotkeyhint"
# tray = true  # 仅在软件支持托盘托管时启用

[run]
program = "HotkeyHint.exe"
args = []
cwd = 'C:\Software\HotkeyHint'

[source]
kind = "local"
path = 'C:\Software\HotkeyHint'
```

`source.path` 和 `run.cwd` 都记录原文件夹的规范化绝对路径。卸载会删除整个软件文件夹，原文件夹保持不变。

## 拷贝登记

`aineo register <路径> --id admask --copy --entry "python admask.py"` 会把原文件夹的内容复制到 `apps/admask/app/`。下面是对应的清单示例。

```toml
id = "admask"
name = "AdMask"
version = ""
description = ""

[run]
program = "python"
args = ["admask.py"]
cwd = "app"

[source]
kind = "copy"
```

```text
apps/admask/
├─ aineo.toml     清单
├─ app/           本体，包含 admask.py
├─ config/        软件配置（可选）
└─ logs/          日志（可选）
```

普通卸载删除清单、本体和日志等，只保留 `config/`。若没有配置，软件文件夹一起删除。需要彻底删除时，在卸载时使用 `aineo uninstall admask --purge`。没有清单的文件夹不参与扫描和卸载。保留的文件夹仍占用原 ID，只有 `install` 可以接续仅含 `config/` 的软件文件夹。

## 如何识别运行中的软件

aineo 优先按 `logs/run.json` 里的 PID 和启动时间识别自己启动的软件。查询外部进程和停止软件时，必须读到与入口一致的完整程序路径。Windows 系统目录里的程序不参与外部匹配。多个进程符合条件时，选最早启动的一个。

**共用解释器时务必在 `run.args` 写明脚本路径，或用 `-m` 加模块名**，例如 `args = ["admask.py"]` 或 `args = ["-m", "tools.a"]`。程序路径匹配后，按以下顺序判断：

1. 没有参数时，只看程序。
2. 参数中第一个指向已存在普通文件的参数叫脚本参数。清单中的相对路径按 `run.cwd` 解析，进程中的相对路径按该进程的工作目录解析。两边的脚本路径规范化后必须相同，Windows 忽略路径大小写。脚本前的解释器选项可以不同，脚本后的清单参数必须逐项匹配，进程末尾可以有额外参数。比如清单写 `["main.py", "work"]`，可以识别 `python -X utf8 main.py work --quiet`，但会排除 `python editor.py main.py work`。
3. 清单没有脚本参数，且参数全是选项时，只有自带程序才只看程序路径。自带程序指位于 `run.cwd`、原地登记的 `source.path` 或软件文件夹内的程序。选项以 `-` 开头，Windows 上也可以用 `/` 开头。例如清单只写了 `--minimized`，双击启动或读不到命令行时仍能识别自带程序。
4. 其他情况下，进程参数必须以清单参数开头，逐项匹配，末尾可以多带参数。例如自带解释器的清单写了 `["-m", "tools.a"]`，能识别 `python -m tools.a --quiet`，不会把 `python -m tools.b` 或 `python other.py` 认成自己。子命令 `serve` 或 `--port 8080` 中的值也要匹配。

需要核对参数却读不到命令行，或无法确定相对脚本路径时，该进程不算匹配。旧清单无需修改。通过其他脚本或不同脚本参数启动的进程可能会显示为未运行。

### 进程开关

`[[toggle]]` 的 `process` 控制沿用上述参数规则。字符串数组 `process_args` 声明识别参数，和 `process` 支持相同的路径变量，写了就按它核对。没写时，省略 `process` 或指定与入口相同的程序会核对 `run.args`，指定其他程序只看程序。单独写 `process_args` 会导致清单校验失败。

有的入口脚本拉起后台服务后自己就退出。这时可以让开关指向服务脚本，两者共用同一个解释器也行。开关显示的就是服务是否在运行，关闭时也只停服务。

```toml
[[toggle]]
id = "worker"
label = "后台任务"
controls = ["process"]
process = "{app}/runtime/pythonw.exe"
process_args = ["{app}/worker.py", "sync"]
```

指定其他共用解释器时，务必在 `process_args` 写明脚本路径，或用 `-m` 加模块名。关闭开关会结束所有匹配的进程。只有无参数的进程开关在读不到程序路径时才按进程名匹配。`process_args` 只用于识别，打开开关仍按已有的计划任务或入口启动。

## 从 GitHub Release 安装

从[软件目录](catalog.md)安装时，安装器在清单顶层写入可选字段 `catalog`，值为目录中的软件 ID。旧清单无需修改。直接按仓库安装时省略该字段，更新仍按 `[source]` 中的实际来源进行。

`aineo install owner/tool` 也接受 `github.com/owner/tool` 和 `https://github.com/owner/tool`。默认按仓库名生成 ID，可用 `--id` 指定。安装只准备本体和清单，不执行程序。

```toml
id = "tool"
name = "tool"
version = "v1.2.0"
# catalog = "tool"  # 仅从软件目录安装时写入
description = ""

[run]
program = "tool.exe"
args = []
cwd = "app"

[source]
kind = "github-release"
repo = "owner/tool"
tag = "v1.2.0"
asset = "tool-win-x64.zip"
sha256 = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
verified = true
```

仅安装 zip 或单个免安装 exe。候选不唯一时，按文件名中的词匹配平台、架构和工具链。先排除其他平台和不兼容架构（`darwin` 不算 Windows），优先本机架构（如 `x86_64`、`amd64`、`win64` 同属 x64）。有 `msvc` 时淘汰仅标 `gnu` 的候选。仍无法确定时用 `--asset 文件名` 指定。安装程序不受支持。清单的 `version` 与 `source.tag` 一致，`sha256` 是下载资产的摘要。仅在缺少摘要且安装时明确指定 `--no-verify` 的情况下，记录 `sha256 = ""`、`verified = false`。已有摘要始终校验。

## 从 Git 仓库安装

最新 Release 接口返回 404 时，aineo 用系统 Git 浅克隆仓库到 `app/`。例如 `aineo install owner/demo --entry "python main.py"` 可生成如下清单。

```toml
id = "demo"
name = "demo"
version = "0123456"

[run]
program = "python"
args = ["main.py"]
cwd = "app"

[source]
kind = "git"
url = "https://github.com/owner/demo"
rev = "0123456789abcdef0123456789abcdef01234567"
```

`rev` 保存完整提交号，`version` 取前七位。两种安装来源都优先使用本体自带的 `app/aineo.toml` 中的名称、说明和 `[run]`，其中工作目录相对于本体。例如自带清单的 `cwd = "bin"` 在软件清单中指向 `app/bin`。没有自带清单时使用 `--entry`，未指定时取本体顶层唯一的 exe。

`aineo update <id>` 按来源检查 Release 标签或通过 `git pull --ff-only` 拉取提交。更新 Release 时重新选择并校验资产，缺少摘要则停止。更新不覆盖 `config/`，卸载规则与拷贝登记相同。原地登记和拷贝登记不支持更新。

## 字段和校验

| 字段 | 约定 |
|---|---|
| `id` | 必须与软件文件夹名一致，长度 1–64，只允许 `a-z`、`0-9`、`-`。默认从原文件夹名生成，小写化并合并分隔符，去掉首尾连字符。生成失败或重名时用 `--id` 指定。 |
| `name` | 显示名称，登记时使用原文件夹名。 |
| `category` | 可选主分类。桌面按偏好中的名单排序，未填写或不在名单中时归入未分类。 |
| `tags` | 可选字符串数组，供搜索和按标签分组。 |
| `homepage` | 可选主页，仅接受 HTTP 或 HTTPS 网址。GitHub 安装自动填写仓库网址。 |
| `version`、`description` | 版本和说明，省略时为空字符串。 |
| `run.program` | 相对工作目录的程序名或 PATH 中的命令，不能是空字符串或纯空白。 |
| `run.args` | 字符串数组，每个元素是一个参数，省略时为空数组。 |
| `run.cwd` | 工作目录，使用绝对路径或相对于软件文件夹的路径。 |
| `source.kind` | 支持 `local`、`copy`、`github-release` 和 `git`。各来源字段见上例。 |

指定 `--entry` 时按 Windows 命令行规则拆分程序和参数。路径中的反斜杠会保留，带空格的路径用双引号包住。例如在 PowerShell 中写 `--entry '"C:\Program Files\x\a.exe" --flag'`，清单中得到 `program = 'C:\Program Files\x\a.exe'` 和 `args = ["--flag"]`。未指定时只查找顶层的 exe 文件，必须恰好有一个。登记不会启动程序。

原有 `local` 和 `copy` 清单无需迁移。旧草案的单字段 `entry` 应拆为 `[run]` 下的三个字段。扫描时跳过安装暂存目录 `.staging-<id>`，遇到无效清单时仍列出文件夹名和原因，其他软件正常显示。

## 界面地址与分组

`[ui]` 可省略。声明后，`url` 必填，须为带主机名且不含用户名或密码的 HTTP 或 HTTPS 网址。`homepage` 指向项目主页，`ui.url` 指向软件的管理界面。用 `aineo info <id>` 查看地址，用 `aineo open <id>` 或详情页、托盘里的「打开界面」访问。

aineo 直接探测主机的 TCP 端口（HTTP 默认 80，HTTPS 默认 443）。能连上就打开网址。连不上且软件未运行时先启动入口，运行中只等待。若入口会自行打开界面，填 `auto_open = true`（默认 `false`），本次由 aineo 启动时只等就绪，避免重复打开。30 秒仍连不上时请检查运行日志。

`[[toggle]]`、`[[setting]]` 和 `[[action]]` 都可写 `group`，去掉首尾空白后不能为空。详情页依次查看开关、设置项、操作，按组名首次出现的顺序生成卡片。未分组的操作放在标题下，未分组的开关与设置项放在「设置」卡片。旧清单无需迁移。

以下为 `apps/collector/aineo.toml` 的完整示例。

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
apply = "hot"
group = "采集来源"

[[action]]
id = "sync"
label = "立即同步"
help = "检查订阅源中的新内容"
args = ["--sync"]
group = "采集来源"
```

## 配置文件和设置项

`[[config]]` 的 `format` 支持 `json`、`toml`、`ini`、`yaml`。省略时按 `path` 的扩展名推断，`.yaml` 和 `.yml` 都对应 `yaml`。例如要修改 `config/ui.yml` 中第一项的显示状态，可以声明以下设置项。

```toml
[[config]]
id = "ui"
path = "config/ui.yml"

[[setting]]
id = "visible"
config = "ui"
key = "items.0.visible"
type = "bool"
label = "显示第一项"
```

YAML 仅支持单文档。点分路径中的数字从 0 开始索引序列。设置项只能修改已有标量，保留文件中的其他字节，不新增键、不改集合，也不改别名或锚点关联的值。用 `aineo config` 写入整份原文时会先校验语法。

## 全局快捷键

全局快捷键是在任何窗口按都生效的按键组合。设置项声明 `type = "hotkey"` 后，aineo 的设置接口统一用标准文本数组表示它的值，例如 `["F9"]`，空数组是没设。按键组合由 Ctrl、Alt、Shift、Win 加一个键组成，标准写法为 `Ctrl+Alt+Shift+Win+键`；大小写、修饰键顺序和 `Control`、`Super`、`Esc`/`Escape`、`PrtSc`/`PrintScreen` 等常见别名视为相同。

`hotkey_format` 指定软件配置文件里的实际写法，默认 `text`：

| 值 | 适用配置 | 文件里的写法 |
|---|---|---|
| `text` | 全部 | 一个文本，如 `"Ctrl+Alt+K"`，空字符串是没设 |
| `portable-list` | 仅 JSON | `[{"portable":"F3"}]`，一个功能可有多组，空数组是没设；改写时保留列表项里不认识的字段 |
| `hotkeyf` | 全部 | Win32 `HOTKEYF` 数字，低字节是虚拟键码，高字节是修饰键（Shift 1、Ctrl 2、Alt 4），`0` 是没设；不支持 Win 键 |

`text` 和 `hotkeyf` 最多一组。读不懂的原值会显示为「读不出」，不会当成没设，也不会自动改写。`enabled_by = "<布尔设置项 id>"` 指向同一软件里控制快捷键总开关的布尔设置项，总开关关闭时该快捷键不生效，也不参与冲突判断。

写死在本程序里、aineo 改不了的全局快捷键用 `[[hotkey]]` 声明，可写 `id`、`label`、`keys`、可选的 `group`、`help` 和 `enabled_by`。固定快捷键在总表中不可修改，仍参与冲突判断。例如：

```toml
[[setting]]
id = "capture"
label = "截图"
config = "data"
key = "hotkeys.capture"
type = "hotkey"
hotkey_format = "portable-list"
enabled_by = "hotkeys-enabled"
group = "快捷键"

[[hotkey]]
id = "pin"
label = "窗口置顶"
keys = "Ctrl+Shift+T"
group = "快捷键"
```

`hotkey_format` 只能写在 `type = "hotkey"` 的设置项上，`enabled_by` 还可以写在 `[[hotkey]]` 上；`portable-list` 只能用于 JSON 配置；按键写法无效、`enabled_by` 引用不存在或非布尔设置项都会报出具体项 ID。用 `aineo hotkeys [--json]` 汇总所有软件的快捷键，冲突项排在前面。用 `aineo set <软件> <设置项> "Ctrl+Alt+K"` 修改，多组用逗号分隔，空字符串清空。

## 管理主分类和标签

旧清单无需迁移。根目录的 `settings.toml` 可用 `categories = ["AI", "硬件", "系统工具", "媒体", "开发", "其他"]` 指定顺序，这是默认名单。用 `aineo categories` 查看，追加 `--add 名称`、`--rename 旧名 新名` 或 `--remove 名称` 编辑。改名同步修改清单，删除清空对应软件的主分类。

用 `aineo category hotkeyhint 系统工具` 指定名单中的主分类，用 `aineo category hotkeyhint --clear` 清空。用 `aineo tag hotkeyhint --add 输入 --remove 键盘` 修改标签。更新软件保留用户选择。

## 开关的开机自启来源

已有的 `autostart = { schtask = "任务名" }` 和 `autostart = { run_key = "名称" }` 仍然有效。接管自启后，软件 `demo` 的开关示例如下。

```toml
[[toggle]]
id = "enabled"
label = "启用"
controls = ["process", "autostart"]
autostart = { aineo = "demo" }
```

`aineo` 的值必须等于当前软件 ID。请通过桌面或 `aineo toggle demo enabled --takeover` 接管，手改清单不会创建任务和备份。任务 `\aineo\demo` 调用根目录的 `aineo.exe autostart demo`，是否启动由 `apps/demo/autostart.json` 中的 `enabled` 决定。请保留该文件，里面还保存着还原所需的原任务 XML。迁移生成的 `schtask` 仍可指向同名任务，有接管记录时同样通过 `enabled` 控制。

最高权限任务会让 aineo 和软件以管理员权限运行。不要将根目录或入口程序放在多人共用的可写目录。

## 配置方案

配置方案是独立的 UTF-8 TOML 文件，扩展名为 `.aineo-profile`。例如软件 `tool` 声明了数字设置项 `size`，还有一个只控制布尔设置项的开关 `show`，即可分享以下方案。

```toml
version = 1
app = "tool"
name = "紧凑显示"
description = "缩小字号并显示面板"

[settings]
size = 12

[toggles]
show = true
```

两个表都使用清单 ID。只接受版本 1。设置值沿用清单类型，配置型开关只接受布尔值。旧清单无需修改。数字设置项可选填 `min` 和 `max`，上下限均包含边界，省略的一端不设限。单项写入、配置方案预览与套用都会校验这些限制。

```toml
[[setting]]
id = "size"
label = "字号"
config = "ui"
key = "font.size"
type = "number"
min = 8
max = 36
```

```text
aineo profile export tool --name 紧凑显示 --description 缩小字号 -o compact.aineo-profile
aineo profile preview tool compact.aineo-profile
aineo profile apply tool compact.aineo-profile
aineo profile undo tool
aineo profile list tool
```

省略 `-o` 时输出到标准输出。套用时先显示对比，只有确认后才写入。已确认时可加 `--yes`。详情页可勾选要导出的项、选择文件或打开推荐方案。把文件拖入窗口时，若未安装对应软件，可按共同设置项数量从多到少选择目标。

每个改动的已有配置文件备份一次。套用失败时恢复本次改动。只有发生改动的成功套用才替换软件文件夹中的 `profile-undo.json`。撤回会还原备份，移除由本次套用新建的文件。若文件在套用后又被编辑，撤回会停止以保留后续编辑。撤回记录引用的备份受保护，可能暂时多保留一份。
