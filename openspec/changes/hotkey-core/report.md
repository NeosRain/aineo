# hotkey-core 实现报告

## 状态

完成。Codex、Gemini 先后因额度用完停下，DeepSeek 写完实现但沙箱里跑不了命令，编译、测试、审查和修正由主会话完成。

## 改动文件

- `crates/aineo-core/src/hotkeys.rs`：实现 `Combo` 解析/标准文本/别名/键表/Win32 修饰值/虚拟键码/`HOTKEYF` 互转，三种写法读写转换，`overview`、`resolve_conflicts`、`check`、`assign`；保留并接入场景测试。
- `crates/aineo-core/src/manifest.rs`：校验 `type = "hotkey"`、`hotkey_format`、`enabled_by`、`[[hotkey]]` 的字段归属/引用/按键写法/ID 与分组，并规范化快捷键默认值为标准文本。
- `crates/aineo-core/src/settings.rs`：快捷键设置项在设置接口中统一为文本数组；缺省为 `[]`，读不懂原值为 `null` 且不回落默认值；补充快捷键默认值与写入校验。
- `crates/aineo-core/src/settings/document.rs`：两种读法统一解码；写入时按 `hotkey_format` 编码，`portable-list` 保留列表项其他字段；拒绝改写读不懂的原值；复用原有锁、备份和原子替换。
- `crates/aineo-core/src/profile.rs`：配置方案导出包含快捷键数组，套用/预览按快捷键类型校验。
- `crates/aineo-core/src/check.rs`：体检对值像按键组合的文本快捷键设置项给出改为 `hotkey` 的建议。
- `crates/aineo-core/src/lib.rs`：导出 `hotkeys` 模块（上一位已接好的模块声明保留）。
- `crates/aineo-core/src/registry.rs`、`crates/aineo-core/src/install.rs`：清单新增 `hotkey` 段的初始化和安装清单复制（上一位已改好的字段接线保留）。
- `crates/aineo-cli/src/main.rs`：新增 `aineo hotkeys [--json]`，冲突在前；`aineo set` 的快捷键项接受逗号分隔多组和空字符串清空。
- `crates/aineo-cli/tests/cli.rs`：保留场景测试 `列出并修改快捷键`。
- `crates/aineo-mcp/src/lib.rs`：更新 `set_setting` 工具说明，提示快捷键项传标准文本数组、空数组清空。
- `apps/desktop/src/model/settings.ts`：`Kind`/`Value` 增加 `hotkey` 与 `string[]`，按逗号显示和提交，空输入提交 `[]`。
- `apps/desktop/src/SettingsRows.tsx`：详情页和搜索结果把快捷键项显示为文本框，数组值做内容比较避免无改动提交。
- `apps/desktop/src/model/settings.test.ts`、`apps/desktop/src/SettingsRows.test.tsx`：保留场景测试。
- `docs/manifest.md`、`docs/integration.md`：补充快捷键设置项、三种写法、`[[hotkey]]`、命令和体检说明。
- `openspec/changes/hotkey-core/report.md`：本报告。

## 关键决定与理由

- **接口统一文本数组，差异留在读写层**：`Document::lookup`/`Document::edit` 集中处理 `text`、`portable-list`、`hotkeyf`，界面、配置方案和冲突判断只看到标准 `["Ctrl+Alt+K"]`。
- **缺省与读不懂分开**：`type = "hotkey"` 缺文件/缺键且无默认值时为 `[]`；存在但解不出的原值返回 `null`、`is_default=false`，总表给出「读不出」且 `editable=false`，写入时拒绝覆盖原值，避免擅自改写用户配置。
- **`portable-list` 保留未知字段**：写入时先按组合找回原列表项，剩下的按顺序沿用，只替换/补上 `portable`；清空写 `[]`。`portable-list` 在清单校验阶段限制为 JSON 配置。
- **固定快捷键保护**：`[[hotkey]]` 只读且参与冲突；`assign` 预检 `clear` 命中固定/外部/系统占用即拒绝，避免部分写入。
- **改写事务**：`assign` 先按顺序清空其他软件的冲突组合，再用 `settings::set_with_host` 写自己（沿用软件锁、备份、原子替换和动态记录）；失败时按清空前快照恢复对方原文件内容，恢复失败把原因一并返回。每个实际写入项都由设置层记录 `set_setting` 动态，返回需要重启的软件 ID 去重列表。
- **冲突判断纯函数**：`resolve_conflicts` 接收外部占用列表；只统计启用的占用者，两个及以上才标冲突；冲突行稳定排在前面；未启用行标为未启用且不算冲突；同一软件重复也算。
- **体检建议避免误报**：名字像快捷键的 `text` 设置项只有当前值确实能解析为按键组合时才建议改成 `hotkey`，既覆盖真实迁移场景，也不干扰「像凭据的文本设置」既有体检结果。
- **命令行的逗号歧义**：`aineo set` 先尝试把整串解析成单个组合（支持逗号键如 `Ctrl+,`），失败再按逗号拆多组；空字符串清空。
- **单软件降级**：`overview` 按软件收集快捷键，单个软件配置解析失败只写入 `errors` 并跳过该软件，不影响其他软件。

## 测试

规格的 12 个场景没有「红」的记录：写实现的一方跑不了命令，主会话拿到时实现已经写好。

### 红

主会话审查发现两处问题，先补测试复现：

```text
test hotkeys::tests::多个冲突时相同组合相邻 ... FAILED
  left: ["F8", "F9", "F8", "F9"]
 right: ["F8", "F8", "F9", "F9"]
test hotkeys::tests::删掉前一组时其余组保留各自的字段 ... FAILED
  left: Array [Object {"portable": String("Ctrl+F3"), "keep": Number(1)}]
 right: Array [Object {"portable": String("Ctrl+F3"), "keep": Number(2)}]
```

### 绿

```text
cargo test -p aineo-core --lib -- hotkeys guide profile
test result: ok. 30 passed; 0 failed
```

全量结果以合入时的门禁回执为准。

## 风险与未验证项

- `overview` 的 `host` 参数当前未使用（保留公开签名，供后续外部占用/运行状态扩展）；`enabled_by` 通过 `settings::boolean` 读取。
- `check` 的快捷键建议只在当前配置值确实像按键组合时触发；如果设计希望「配置缺失也按名字提示」，需要调整。
- `assign` 回滚时直接按快照恢复对方配置文件，不再为回滚额外记一条动态；清空和自身写入仍各自记动态。
- `resolve_conflicts` 在同一个软件内部重复组合时，`owners` 会列出重复的软件名；是否需要按名字去重尚未确认。
- 外部占用行暂用 `owner` 作为 `app_id`/`id` 占位，后续 `hotkey-owner` 实现时可再定义稳定字段。
- CLI `aineo hotkeys` 的 `errors` 目前打印到标准错误但命令仍返回成功；是否需要非零退出码未在规格中明确。

## 待确认术语 / 需要设计决策的问题

- `[[hotkey]]` 的 `keys` 目前按单组按键组合解析（与场景测试一致）；如果固定快捷键也可能一个功能多组，需要改字段类型和校验。
- `owners` 是否需要去重（同一软件内部重复组合时）。
- 体检的快捷键建议是否需要在配置文件尚未生成/值读不出时也按名称提示。

待确认术语：无（使用了术语表里的「全局快捷键 / 按键组合 / 固定快捷键」及代码名 `Hotkey`、`Combo`、`[[hotkey]]`）。
