# setting-default 交付报告

**状态：完成**。issue #017 的 9 个场景均通过。未改版本、依赖、写入逻辑或旧测试期望，未提交、推送或执行主会话门禁。

## 改动文件

| 文件 | 说明 |
|---|---|
| `crates/aineo-core/src/manifest.rs` | 新增可选的 `Setting.default`，校验默认值并测试错误提示不泄露原值。 |
| `crates/aineo-core/src/settings.rs` | 统一设置视图和关联开关的生效值读取，增加 `is_default` 和读写、配置方案回归测试。 |
| `crates/aineo-core/src/settings/document.rs` | 将 TOML 非有限数字识别为数值越界，避免转成空值。 |
| `crates/aineo-core/src/check.rs` | 缺键时跳过有默认值的设置项，沿用读取层报告的数值越界错误。 |
| `crates/aineo-core/src/check/tests.rs` | 验证缺文件、混合缺项、只缺有默认值的项和现有值错误。 |
| `crates/aineo-cli/src/main.rs` | 仅在使用默认值时给值加上「（默认）」。 |
| `crates/aineo-cli/tests/cli.rs` | 区分默认值和文件中与默认值相等的显式值，核对文本及 JSON。 |
| `crates/aineo-mcp/src/lib.rs` | 仅补充 `get_settings` 的 `is_default` 说明。 |
| `apps/desktop/src/SettingsRows.tsx` | 详情和搜索共用的设置行在控件左侧显示「默认」。 |
| `apps/desktop/src/SettingsRows.test.tsx` | 测试开关状态、关闭请求、未设置提示和搜索中的四种控件。 |
| `apps/desktop/src/model/settings.ts` | 补充来源字段，汇总时单列空布尔项。 |
| `apps/desktop/src/model/settings.test.ts` | 验证全空、混合开关、默认值和其他项目的汇总顺序。 |
| `apps/desktop/src/model/search.test.ts` | 按 TypeScript 编译要求，仅给现有测试数据补 `is_default: false`。 |
| `apps/desktop/src/SearchResults.test.tsx` | 按 TypeScript 编译要求，仅给两条现有搜索测试数据补 `is_default: false`。 |
| `apps/desktop/src/i18n.ts` | 增加「默认」和「N 项未设置」文案。 |
| `apps/desktop/src/style.css` | 按样图 A 使用主题色绘制小标签。 |
| `docs/integration.md` | 说明何时填写默认值和 YAML 限制，补充采集示例。 |
| `openspec/changes/setting-default/report.md` | 记录实现取舍、验证输出及未验证项。 |

## 关键决定与理由

- 仅在文件不存在、缺键或值为 `null` 时使用清单声明的默认值。配置文件读取或解析失败仍保留错误，值为 `null` 且 `is_default=false`。显式值即使与默认值相同也不标默认。
- 现有 JSON、YAML 等读取器可返回与声明类型不同的标量，旧测试「读取yaml各类标量」依赖这个行为。未声明默认值时保留原行为。声明后遇到类型错误或读取失败则显示未设置。能读出的越界数字仍显示原值，由体检报告问题。TOML 的非有限数字在读取层报错，避免误用默认值。
- `settings::problem` 用于校验清单。配置方案继续读文件原值，查看不创建或修改配置文件。YAML 写入仍要求已有键。
- 除指定文件外，仅按编译补字段的许可修改了上表两处搜索测试数据。TypeScript 在这两个文件中报告了 3 处缺失必填字段的 TS2322。

## 测试

新增 6 个 Rust 测试、3 个前端测试。场景 1、3、8 合并覆盖四类设置和四种文件格式，其余覆盖关联开关、分组、清单校验、体检、CLI、详情和搜索。另测配置方案导出及预览。

### 红

`cargo test -p aineo-core -p aineo-cli --lib --test cli --no-fail-fast -- 默认` 退出码 1，首次输出节选如下。

```text
test 设置列表标出默认值 ... FAILED
assertion failed: text.contains("帧率 = 60")
test manifest::tests::默认值不合法时指出设置项 ... FAILED
test settings::tests::没写进文件时用默认值 ... FAILED
test settings::tests::改过后不再标默认 ... FAILED
test check::tests::有默认值的设置不提醒缺失 ... FAILED

assertion `left == right` failed: data.json
  left: Null
 right: Bool(true)

  left: "mixed"
 right: "on"

  left: ["配置文件「config/data.json」中找不到设置项：可见、名称"]
 right: ["配置文件「config/data.json」中找不到设置项：名称"]
```

在 `apps/desktop` 运行 `node node_modules/vitest/vitest.mjs run src/model/settings.test.ts src/SettingsRows.test.tsx`。首次启动进程被沙箱拒绝（`spawn EPERM`），获准重跑后退出码 1，断言失败如下。

```text
× 未设置的布尔项不算关着 5ms
× 默认开的开关点一下写入关 14ms
× 搜索结果的四种设置都标出默认值 11ms
Expected: "1 项未设置"
Received: "已关闭"
Tests  3 failed | 10 passed (13)
```

补测文件中能读取的越界数字时，复用完整写入校验会误隐藏实际值，退出码 1。

```text
assertion `left == right` failed: [[items]]
n=101

  left: Null
 right: Number(101)
```

### 绿

`cargo test` 在沙箱中有 3 个既有 CLI 测试因 `taskkill` 被拒绝失败。获准在沙箱外重跑后退出码 0，共 371 项通过。以下为输出节选。

```text
test 设置列表标出默认值 ... ok
test result: ok. 36 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 4.85s
test check::tests::当前值与声明不符且不显示原值 ... ok
test check::tests::有默认值的设置不提醒缺失 ... ok
test manifest::tests::默认值不合法时指出设置项 ... ok
test settings::tests::配置方案只看写进文件的值 ... ok
test settings::tests::读取yaml各类标量 ... ok
test settings::tests::没写进文件时用默认值 ... ok
test settings::tests::改过后不再标默认 ... ok
test result: ok. 266 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 8.23s
```

在 `apps/desktop` 运行 `node node_modules/typescript/bin/tsc --noEmit` 和 `node node_modules/vitest/vitest.mjs run --pool=threads --reporter=verbose`，退出码均为 0。

```text
 ✓ src/model/settings.test.ts > 未设置的布尔项不算关着 0ms
 ✓ src/SettingsRows.test.tsx > 默认开的开关点一下写入关 18ms
 ✓ src/SettingsRows.test.tsx > 搜索结果的四种设置都标出默认值 10ms
 Test Files  14 passed (14)
      Tests  63 passed (63)
```

用临时根目录加载接入规范中的采集示例，确认查看没有生成配置文件。执行一次 `aineo set collector feed false` 后，文件中的 `feed.enabled` 为 `false`，验证退出码 0。

```text
  feed  采集订阅源 = true（默认）  "bool"  "hot"
  feed  采集订阅源 = false  "bool"  "hot"
```

`cargo fmt --all`、`cargo fmt --all --check`、`cargo clippy --all-targets -- -D warnings` 和 `git diff --check` 的退出码均为 0。

```text
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 2m 40s
```

## 风险与未验证项

- 标签和开关使用 React 静态渲染验证，模拟 Fluent UI 的变更事件并检查传给 Tauri 的写入参数。核心和 CLI 另外验证真实文件写入。未在运行中的桌面窗口做鼠标点击或视觉验收。
- 默认值准确性取决于清单作者核实软件行为。YAML 缺键时可以显示默认值，仍不能新增键。
- `cargo xtask gate` 按任务分工由主会话执行，本次未运行。

## 待确认术语 / 需要设计决策的问题

无。
