# yaml-config：设置项支持 YAML 配置文件；--entry 按 Windows 规则拆分（issue #010）

用户已批准，直接开工。update-check 的 helper 把「不杀进程、只等退出」守得很严，config-profiles 的整批回滚也很干净；这次同样要求「只动目标值，其余一个字节都不变」。

## 背景（已核实的事实）
- 用户想用 aineo 管 Auto Dark Mode，它的设置在 `%APPDATA%\AutoDarkMode\config.yaml`（YamlDotNet 写出，块式映射，无注释；含 `Sunrise: 2026-04-09T07:00:00.0000000`、`PollingCooldownTimeSpan: 1.00:00:00`、`DarkThemePath: `（空值）、`LightHex: ''`、`ApplyFlags: []` 这类值）。它自己会监视并重读这个文件。
- 配置文件格式由 `crates/aineo-core/src/settings/document.rs` 的 `Document`（Json/Toml/Ini）处理：`parse` / `get` / `edit`。`manifest.rs` 约 286–294 行按扩展名推断 `format`，只认 `ini|json|toml`。原文读写（`aineo config`）和配置方案都走同一套。
- INI 已有先例：`replace_ini` 只替换原文里的值，再重新解析确认命中。
- issue #010：`registry::resolve_entry` 用 `shell_words::split`（POSIX 规则）拆 `--entry`，`bin\snow_shot.exe` 变成 `binsnow_shot.exe` 且登记成功。安装（目录条目的 `entry`）走同一函数。

## 要做
1. **YAML 格式**：`format = "yaml"`，扩展名 `.yaml` / `.yml` 自动推断。`Document::Yaml` 保存原文。
   - 解析/定位用 `saphyr-parser` 的事件流和 span，**禁止手写 YAML 解析器**。
   - `get`：按点分路径（数字段为序列下标）找到标量。未加引号的 `true/false`→bool，整数/小数→number，其余→字符串；带引号的一律字符串；空值和 `~`/`null`→`null`。路径落在映射/序列上→`None`。
   - `edit`：只把目标标量在原文中的那一段替换成新文本，**其余字节原样保留**（BOM、换行符、缩进、其他值的写法都不变）。新文本：bool 写 `true`/`false`；number 写数字；字符串若按 YAML 1.2 核心模式会被读成非字符串、为空或含特殊字符，就写双引号并转义，否则原样写。改完重新解析，读回值必须等于写入值，否则报错不写。
   - 目标键不存在、路径穿过标量、目标是映射/序列、文件含多个文档、有锚点/别名指向目标：报「设置项「…」的路径「…」与配置结构不符」或「无法保留原文修改 YAML 设置项」，不写文件。
   - 原文写入（`aineo config` 从文件写）对 YAML 做语法校验，不合法拒绝。
2. **issue #010**：`resolve_entry` 改用 `winsplit::split`（CommandLineToArgvW 规则），去掉 `shell-words` 依赖。反斜杠原样保留，双引号包住带空格的路径。
3. 文档：`docs/manifest.md`、`docs/integration.md` 的格式列表加上 yaml；`aineo guide` 文本同步。

## 不做
- 往 YAML 里新增不存在的键；改映射/序列；多文档 YAML。
- 为 Auto Dark Mode 写清单（主会话在合入后做）。

## 场景清单
- 场景 1：清单里 `path` 是 `.yaml`/`.yml` 未写 format，推断为 yaml；format 写错仍报无效 → `aineo_core::manifest::tests::按扩展名推断yaml`
- 场景 2：读取 bool、整数、小数、带引号字符串、未加引号字符串、空值、嵌套路径、序列下标 → `aineo_core::settings::tests::读取yaml各类标量`
- 场景 3：改一个布尔值后，除这个值外文件逐字节相同（含 BOM、CRLF、其他值的写法如 `1.00:00:00`、`''`、`[]`、日期时间） → `aineo_core::settings::tests::改yaml只动目标值`
- 场景 4：写入字符串 `true`、`123`、空串、带冒号和 `#` 的文本，读回仍是同一字符串 → `aineo_core::settings::tests::yaml字符串必要时加引号`
- 场景 5：select 设置项改 `Mode: Switch` → `AlwaysDark`，读回一致 → `aineo_core::settings::tests::yaml下拉项`
- 场景 6：路径不存在、指向映射、多文档时报错，文件不变 → `aineo_core::settings::tests::yaml结构不符拒绝写入`
- 场景 7：改 YAML 设置项会留备份，可用 restore 还原 → `aineo_core::settings::tests::yaml写入有备份`
- 场景 8：原文写入不合法 YAML 被拒绝，文件不变 → `aineo_core::settings::tests::yaml原文写入校验`
- 场景 9：配置方案导出/套用 YAML 设置项正常 → `aineo_core::profile::tests::yaml方案套用`
- 场景 10：`--entry 'bin\snow_shot.exe'` 得到程序 `bin\snow_shot.exe`；`"C:\Program Files\x\a.exe" --flag` 得到带空格路径和参数（issue #010） → `aineo_core::registry::tests::入口保留反斜杠`
- 场景 11：CLI `aineo register <dir> --entry 'bin\x.exe'` 生成的清单 program 为 `bin\x.exe`（issue #010） → `tests/cli.rs::命令行登记保留入口反斜杠`

## 依赖
- `saphyr-parser = "0.4.1"`：YAML 事件流解析，提供 span 定位标量原文。
- `winsplit = "0.1.0"`：按 Windows CommandLineToArgvW 规则拆命令行。
两者主会话已加进 `crates/aineo-core/Cargo.toml`。`shell-words` 由实现方在改完后删除。

## 决策
- YAML 只做「原文替换目标标量」，不走反序列化再序列化：重写会把空值变成 `null`、改掉引号和日期写法，YamlDotNet 这类软件可能读不回。
- 不支持新增键：YAML 插入要决定缩进和位置，容易写坏；声明的设置项应指向已有键。
- `--entry` 用 Windows 规则：aineo 只在 Windows 上登记，用户写的都是 Windows 路径。
