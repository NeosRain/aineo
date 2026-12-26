# tray-groups 交付报告

**状态：完成。** `cargo xtask gate` 通过。未加依赖、未改版本号、未提交或推送。

## 改动文件

- `crates/aineo-core/src/tray/tests.rs` 新增 7 个场景，用临时清单检查菜单 JSON 和悬停文字，旧测试解包普通项后沿用原期望。
- `crates/aineo-core/src/tray.rs` 引入 `Entry`，按清单分组、选取组符号并提供 `tooltip()`。
- `apps/desktop/src-tauri/src/tray.rs` 用同一个函数构建普通项和组内项，启动和刷新均设置悬停提示。
- `openspec/changes/tray-groups/report.md` 记录实现取舍、验证证据和真机走查范围。

## 关键决定与理由

- 普通项沿用原有的 `kind`、`label` 等字段。分组为 `kind = "group"`，含 `label`、`symbol`、`items`。CLI 和 MCP 直接序列化菜单，无需调整。
- 以实际进入托盘的开关、布尔和单选设置项、操作判定是否分组。仅文本或数字设置项写了分组时，不给其他托盘项额外套一层。沿用 `describe_with_host` 的生效值和原有遍历顺序。
- 同名组首次出现时确定位置和符号，未写分组的项与显式命名为「其他」的项合并。打开界面、启动或停止、打开详情单独构建。
- 桌面端组名沿用菜单项的 `&` 转义。仅为可用项绑定命令。更新数包含软件和 aineo 自身，菜单与提示共用一次缓存读取，失败时记录错误并省略更新信息。图标、左键行为和更新菜单项位置保持原样。

## 测试

运行 `cargo test -p aineo-core --lib tray::`。新增场景覆盖六项同组、未分组项、首次出现顺序、全无分组、四种首项类型、固定项位置和四种悬停文案。

### 红

首次运行退出码 1，接口尚未定义。

```text
error[E0425]: cannot find function `tooltip` in this scope
   --> crates\aineo-core\src\tray\tests.rs:147:16
    |
147 |     assert_eq!(tooltip(0, 0), "aineo");
    |                ^^^^^^^ not found in this scope

error[E0425]: cannot find function `tooltip` in this scope
   --> crates\aineo-core\src\tray\tests.rs:148:16
    |
148 |     assert_eq!(tooltip(2, 1), "aineo（2 个运行中，1 个更新）");
    |                ^^^^^^^ not found in this scope

error[E0425]: cannot find function `tooltip` in this scope
   --> crates\aineo-core\src\tray\tests.rs:149:16
    |
149 |     assert_eq!(tooltip(2, 0), "aineo（2 个运行中）");
    |                ^^^^^^^ not found in this scope

error[E0425]: cannot find function `tooltip` in this scope
   --> crates\aineo-core\src\tray\tests.rs:150:16
    |
150 |     assert_eq!(tooltip(0, 1), "aineo（1 个更新）");
    |                ^^^^^^^ not found in this scope

For more information about this error, try `rustc --explain E0425`.
error: could not compile `aineo-core` (lib test) due to 4 previous errors
```

补上 `Entry` 类型和返回旧文案的接口后再次运行，退出码 1。新增 7 项均失败，默认枚举序列化还导致原有的 `open_ui` 断言失败。

```text
failures:
    tray::tests::全无分组时菜单保持扁平
    tray::tests::分组符号按组内首项类型选
    tray::tests::分组顺序按首次出现排列
    tray::tests::固定项不参与分组
    tray::tests::悬停提示按运行和更新数拼文字
    tray::tests::按组收进同一个分组
    tray::tests::有界面的软件总在托盘列出
    tray::tests::未分组项归入其他分组

test result: FAILED. 10 passed; 8 failed; 0 ignored; 0 measured; 255 filtered out; finished in 0.12s

error: test failed, to rerun pass `-p aineo-core --lib`
```

保留普通项 JSON 后，原有测试与扁平场景通过，剩余 6 项失败。同组场景的实际差异如下。

```text
  left: ["启动", "运行并开机自启", "总开关", "ctrl", "alt", "shift", "win", "tab", "esc", "打开详情"]
 right: ["启动", "其他", "提示方式", "打开详情"]
```

### 绿

分桶后通过 16 项，补上组符号后通过 17 项，完成悬停文字后退出码 0。以下为输出节选。

```text
test tray::tests::悬停提示按运行和更新数拼文字 ... ok
test tray::tests::分组符号按组内首项类型选 ... ok
test tray::tests::按组收进同一个分组 ... ok
test tray::tests::未分组项归入其他分组 ... ok
test tray::tests::全无分组时菜单保持扁平 ... ok
test tray::tests::分组顺序按首次出现排列 ... ok
test tray::tests::固定项不参与分组 ... ok
test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 255 filtered out; finished in 0.12s
```

### 门禁与 CLI 验证

- `cargo fmt --all` 已执行，`cargo fmt --all --check` 和 `git diff --check` 退出码均为 0。
- `cargo xtask gate` 退出码 0，前端 63 项、Rust 工作区 378 项均通过。门禁包含 `cargo clippy --workspace --all-targets -- -D warnings` 和 `cargo test --workspace`。主仓库回执为 `work/gates/20261226T150453-ai-tray-groups/receipt.json`，已核对 `passed: true`。

```text
== 前端构建：通过（2s）
== 前端测试：通过（5s）
== 格式：通过（0s）
== clippy：通过（95s）
== 测试：通过（125s）
GATE PASSED
```

额外用独立临时根目录执行两次 `aineo tray`。首次创建测试目录时沙箱拒绝访问，清理后在授权环境中重跑成功，退出码 0。验证了显式「其他」与未分组项合并、已适配软件的组内项可用、布尔和单选默认值打勾，去掉分组后恢复扁平输出。

```text
['launch', 'bool', 'select', 'action', 'detail']
CLI tray OK
```

## 风险与未验证项

按分工未启动真实桌面。由主会话在 Windows 托盘走查分组展开、符号显示、组内单选交互，以及启动、刷新后的悬停提示。

前端构建提示部分产物超过 500 kB，工作区测试期间有 `SO_KEEPALIVE` 设置失败的输出。这两项均未导致门禁失败。

## 待确认术语 / 需要设计决策的问题

规格中的 `get_tray` 在源码中名为 `get_tray_menu`，沿用现名。无待决设计问题。
