# tray-unlock 交付报告

状态：完成

## 改动文件

- `crates/aineo-core/src/tray.rs` 直接使用清单名称，保留 `adapted`，删除 `Item.enabled`。
- `crates/aineo-core/src/tray/tests.rs` 覆盖原名与功能一致性，调整分组和固定项的字段断言。
- `crates/aineo-cli/tests/cli.rs` 验证打印的原名和操作项无禁用字段。
- `apps/desktop/src-tauri/src/tray.rs` 启用菜单项并绑定命令，删除执行前的适配检查。
- `crates/aineo-mcp/src/lib.rs` 在工具说明中明确 `adapted` 的含义。
- `docs/integration.md` 说明托盘功能、图标托管与接管确认。
- `openspec/changes/tray-unlock/report.md` 记录实现和验证结果。

## 关键决定与理由

菜单可用性与图标托管分开。普通项、分组项共用原命令路径，保留已有校验及 `NeedsTakeover` 打开主窗口的处理。软件列出条件、分组、符号、悬停提示、环境变量注入和收进溢出区均未改。按工作流由主会话合入时补充 ADR-0012。

## 测试

用临时目录对比同一软件有无 `tray = true` 的菜单，核对开关、布尔设置、操作和固定项，并检查分组子项不含 `enabled`。CLI 另验实际打印结果。

两轮均运行 `cargo test -p aineo-core -p aineo-cli --no-fail-fast -- 未适配软件 打印托盘菜单`，输出节选如下。

### 红

退出码 1。旧模型给未适配软件加后缀，且开关、设置和操作的 enabled 为 false。

```text
test 打印托盘菜单 ... FAILED
  left: String("样例（未适配）")
 right: "样例"
test tray::tests::未适配软件显示原名 ... FAILED
test tray::tests::未适配软件的功能与适配软件相同 ... FAILED
error: 2 targets failed:
    `-p aineo-cli --test cli`
    `-p aineo-core --lib`
```

### 绿

先单跑原名场景通过，再删除字段，三个场景全部通过，退出码 0。

```text
test 打印托盘菜单 ... ok
test tray::tests::未适配软件显示原名 ... ok
test tray::tests::未适配软件的功能与适配软件相同 ... ok
```

以下命令退出码均为 0。

- `cargo fmt --all` 和 `cargo fmt --all --check`
- `cargo clippy -p aineo-desktop --all-targets -- -D warnings`
- `cargo clippy --all-targets -- -D warnings`
- `cargo test -q` 全工作区共 379 项通过，0 项失败。首次沙箱内运行因 taskkill 返回 Access denied 导致三个 CLI 测试失败（退出码 101）。获准在沙箱外重跑通过。安装测试期间出现 SO_KEEPALIVE 警告，21 项安装测试均通过。
- `git diff --check`

## 风险与未验证项

依赖菜单项 enabled 字段的外部 CLI 或 MCP 消费方需同步调整。未手动点击 Windows 托盘或触发接管确认。按分工由主会话运行 cargo xtask gate。

## 待确认术语 / 需要设计决策的问题

无。
