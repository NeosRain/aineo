# settings-write-guard：写设置前统一校验；配置路径统一反斜杠；INI 新增键保留原文（issue #011 #012 #013）

用户已批准，直接开工。yaml-config 里「只替换目标标量、改完回读校验」做得很扎实，这次把同样的严谨带到单项写入和 INI 新增键上。

## 背景（已核实的事实）
- #011：`profile.rs` 的 `problem()` 校验类型、select 可选值、`min`/`max`，只在套用配置方案时用。单项写入 `settings::edit`（CLI `aineo set`、MCP、桌面都走它）不校验。实测清单 `max = 240` 时 `aineo set qtscrcpy max-fps 999` 成功写入 `MaxFps=999`。`SettingView` 没有 `min`/`max` 字段，桌面 `SoftwareSettings.tsx` 的 SpinButton 也没有上下限。
- #012：`settings::expand` 展开 `%APPDATA%`、`{app}`、`{dir}` 后直接拼清单原文，`config_path` 返回 `C:\Users\neos\AppData\Roaming/HotkeyHint/settings.json`；桌面详情页和 `aineo settings` 原样显示。
- #013：`document.rs` `Document::edit` 的 Ini 分支：已有键走 `replace_ini` 原文替换；键不存在时用 rust-ini `write_to_policy` 整份重写，注释、空行全丢（QtScrcpy 的 config.ini 每行上面都有 `;` 注释）。

## 要做
1. **#011**：把 `problem()` 挪到 settings 模块（profile 改为调用它），`settings::edit` 写入前先校验，不通过返回错误（文案沿用「数值越界」「不在可选值中」「应为布尔值」等，带设置项 ID），不写文件、不建备份。`SettingView` 增加 `min`、`max`（`Option<f64>`，无则序列化为 null）。桌面：`model/settings.ts` 的 `Setting` 类型加 `min`/`max`，`parseValue` 对 number 超出范围返回 `undefined`（显示为无效，不保存）；SpinButton 传 `min`/`max`。
2. **#012**：`config_path` 返回的路径在 Windows 上把 `/` 统一成 `\`（只改分隔符，不做其他规范化）。`settings` 视图、错误信息、备份记录都用这个路径。
3. **#013**：INI 键不存在时改为原文插入：目标节存在→在该节最后一个键值行之后插入一行 `key=value`；节不存在→在文件末尾追加空行、`[节]`、`key=value`。换行符跟随文件（有 CRLF 用 CRLF），文件不以换行结尾时先补一个。插入后重新解析，读回值必须等于写入值，否则报错不写。只有文件不存在（无原文）时才用 rust-ini 生成。**禁止手写完整 INI 解析器**：节和键是否命中由 rust-ini 重新解析确认。

## 不做
- 不改 JSON/TOML/YAML 写入逻辑（只加校验）；不改配置方案的行为；不改清单格式。

## 场景清单
- 场景 1：number 设置项 `max = 240`，写 999 报「数值越界」，文件逐字节不变、无备份；写 240 成功（issue #011） → `aineo_core::settings::tests::写入超出范围被拒绝`
- 场景 2：select 写不在选项里的值、bool 写字符串、text 写数字，都被拒绝且文件不变（issue #011） → `aineo_core::settings::tests::写入类型和可选值校验`
- 场景 3：`aineo settings` 的 JSON 输出里设置项带 `min`/`max`，未声明为 null（issue #011） → `aineo_core::settings::tests::设置视图带上下限`
- 场景 4：CLI `aineo set <id> <key> 999` 退出码非零、输出含「数值越界」（issue #011） → `tests/cli.rs::命令行写入越界被拒绝`
- 场景 5：前端 `parseValue("number", "999", [], {min:0,max:240})` 返回 undefined，`"60"` 返回 60，未给范围时不限（issue #011） → `apps/desktop/src/model/settings.test.ts` 用例「数字超出范围视为无效」
- 场景 6：清单 `path = "{dir}/sub/c.json"`，`settings` 视图里的路径不含 `/`，以 `sub\c.json` 结尾（issue #012） → `aineo_core::settings::tests::配置路径统一反斜杠`
- 场景 7：INI 有注释和空行，目标节存在但缺键，写入后只多出一行 `key=value` 紧跟该节最后一个键，其余字节不变（CRLF 文件保持 CRLF）（issue #013） → `aineo_core::settings::tests::ini新增键保留注释`
- 场景 8：INI 目标节不存在，写入后文件末尾追加 `[节]` 和键，原文前缀逐字节不变；文件末尾无换行时也正确（issue #013） → `aineo_core::settings::tests::ini新增节追加到末尾`

## 决策
- 校验放在核心 `edit` 一处，而不是在 CLI/MCP/桌面各做一遍：三个入口共用核心，放一处才不会再漏。
- INI 新增键插在节内最后一个键之后，而不是节标题后：保持用户已有键的顺序，新键显得像「追加」。

## 验收
- 场景清单的测试全部变绿 + `cargo xtask gate` 通过（门禁由主会话跑）
