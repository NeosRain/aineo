# app-settings 设计：清单新段

```toml
id = "tabletcam"
name = "平板摄像头"
[run]
program = "C:/Program Files/TabletCam/tabletcam.exe"
cwd = "C:/Program Files/TabletCam"
[source]
kind = "local"
path = "C:/Program Files/TabletCam"

[[config]]                      # 软件自己的配置文件
id = "ui"
path = "%APPDATA%/TabletCam/ui.ini"   # 支持 %APPDATA% %LOCALAPPDATA% %USERPROFILE% %PROGRAMDATA%、{app}=软件文件夹/app、{dir}=软件文件夹；相对路径相对软件文件夹
format = "ini"                  # json | toml | ini；省略按扩展名推断
apply = "restart"               # 本文件设置项的默认生效方式：hot | restart（默认 restart）

[[config]]
id = "presets"
path = "%APPDATA%/TabletCam/presets.json"   # 没有设置项引用它 → 界面只给原文编辑

[[setting]]
id = "connection-mode"
label = "连接方式"
help = "有线更稳定；无线需要先在平板上开启无线调试"
config = "ui"
key = "connection.mode"         # ini：节.键；json/toml：点分路径，纯数字段为数组下标
type = "select"                 # bool | text | number | select
options = [{ value = "wired", label = "有线" }, { value = "wireless", label = "无线" }]
# apply = "hot"                 # 可单项覆盖
# ini 的 bool 可写 true_value = "1"、false_value = "0"（默认 "true"/"false"）

[[action]]
id = "open-logs"
label = "打开日志文件夹"
program = "explorer.exe"        # 省略则用 run.program；相对路径相对 cwd
args = ["%LOCALAPPDATA%\\TabletCam\\logs"]
timeout_secs = 60               # 默认 60
```

```toml
id = "toggletaskbar"
name = "双击任务栏隐藏"
[run]
program = "C:/Users/neos/Documents/AutoHotkey/ToggleTaskbar.exe"
cwd = "C:/Users/neos/Documents/AutoHotkey"
[source]
kind = "local"
path = "C:/Users/neos/Documents/AutoHotkey"

[[toggle]]
id = "enabled"
label = "双击任务栏切换自动隐藏"
controls = ["process", "autostart"]          # setting | process | autostart，可组合
autostart = { schtask = "AutoHideTaskbarToggle" }   # 或 { run_key = "名称" }（HKCU\…\Run，值=带引号的 run.program + args）
# process = "其它 exe 路径"                   # 省略则用 run.program
# setting = "某个 bool 设置项 id"             # controls 含 setting 时必填
```

## 开关语义
- 状态：每个受控部分各自 on/off；全 on → `on`，全 off → `off`，否则 `mixed`；查询出错的部分带中文 error。
- 打开：autostart → 启用（schtask `/Change /ENABLE`；run_key 写值）；process → 有 schtask 用 `/Run`，否则 `launch::launch`；setting → 写 true。已是 on 的部分跳过。
- 关闭：process → 找进程结束（被拒且有 schtask → `/End`；仍不行 →「需要管理员权限：…」）；autostart → 停用/删值；setting → 写 false。
- 进程查找：按 exe 完整路径（大小写不敏感、去 `\\?\`）；取不到路径的进程按文件名匹配。

## 返回结构（core，serde 可序列化，CLI --json / MCP / 下一单 GUI 共用）
- `settings::describe(home, id) -> AppSettings { configs: [ConfigView { id, path, format, exists, settings: [SettingView { id, label, help, kind, options, apply, value }] }], toggles: [ToggleView { id, label, help, controls, state, parts }], actions: [ActionView { id, label, help }] }`
- `settings::set(home, id, setting, serde_json::Value) -> SetOutcome { needs_restart, backup }`
- `settings::read_raw / write_raw(home, id, config[, text])`；`backup::list / restore`；`toggle::set(home, host, id, toggle, on) -> ToggleView`；`action::run(home, id, action) -> ActionOutcome { code, stdout, stderr, timed_out }`（输出各截断到 64 KB）
- 备份位置：`apps/<id>/backups/<config-id>/<YYYYMMDD-HHMMSS-mmm>.<原扩展名>`；还原前先把当前内容再备份一份。配置文件不存在时写设置项：按格式新建（备份跳过）。
