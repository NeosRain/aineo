# run-handle-leak 交付报告

**状态**　完成。Windows 下五个场景均已通过，门禁由主会话执行。

## 改动文件

- `crates/aineo-handles/src/lib.rs` 实现 `stop_inheriting()`，增加可继承管道的 Windows 回归测试。
- `crates/aineo-cli/src/main.rs` 在解析参数前清理句柄继承标记，出错时向标准错误写一行中文警告并继续执行。
- `crates/aineo-cli/tests/cli.rs` 增加直接捕获、cmd 管道和前台输入输出测试，旧测试「后台启动和停止同步到列表和详情」改为直接捕获，保留原断言和 4 秒阈值。
- `crates/aineo-cli/tests/mcp.rs` 增加 Agent 断开后读取输出结束并确认软件仍在运行的测试。
- `openspec/changes/run-handle-leak/report.md` 记录实现取舍和验证结果。

## 关键决定与理由

- cmd 管道可能保留标准句柄以外的写端。CLI 和 MCP 共用入口，在创建线程和子进程之前统一清理一次，保留 `launch` 的启动、日志和凭据处理。
- Windows 从 4 开始按 4 递增探测，只把 `ERROR_INVALID_HANDLE` 视为空位，查到进程句柄总数或到达 `0x4_0000` 即停止。仅清除 `HANDLE_FLAG_INHERIT`，保留句柄和其他标记。单个句柄查询异常或清理失败后继续，最终返回第一个错误。其他平台直接返回成功。
- 后台测试软件设为 20 秒后自行退出，要求 8 秒内读到管道结束，并确认当时软件仍在运行。CLI 先采集状态、执行停止再断言，MCP 复用 `Client` 的析构清理，独立管道测试终止并回收子进程。前台测试从标准输入发送 `hello`，核对输出 `received-hello` 和退出码 37。

## 测试

在 Windows x86_64、Rust 1.99.1 上，修复前后使用同一条命令。以下为输出摘录，省略构建信息和含临时路径的诊断。

```powershell
cargo test --locked --no-fail-fast -p aineo-handles -p aineo-cli --lib --test cli --test mcp -- 捕获输出启动常驻软件立即返回 经cmd管道启动也立即返回 软件还在运行时断开立即读到结束 前台启动时输入输出照常传递 清理后子进程拿不到管道
```

### 红

保留空实现且未接入 CLI 时，退出码 1。场景 1、2、3、5 都等到软件自行退出，场景 4 已通过。

```text
test 前台启动时输入输出照常传递 ... ok
test 捕获输出启动常驻软件立即返回 ... FAILED
test 经cmd管道启动也立即返回 ... FAILED

---- 捕获输出启动常驻软件立即返回 stdout ----
捕获输出耗时 20.410005s
---- 经cmd管道启动也立即返回 stdout ----
捕获输出耗时 20.4317523s

test result: FAILED. 1 passed; 2 failed; 0 ignored; 0 measured; 32 filtered out; finished in 20.67s

test 软件还在运行时断开立即读到结束 ... FAILED
断开后等待输出结束耗时 20.3791118s
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 15 filtered out; finished in 20.48s

test tests::清理后子进程拿不到管道 ... FAILED
等待管道结束耗时 20.3223222s
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 20.35s
```

### 绿

只实现清理函数后，`cargo test --locked -p aineo-handles --lib` 退出码 0。

```text
test tests::清理后子进程拿不到管道 ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.03s
```

接入 `main()` 后首次联跑，沙箱拒绝 `taskkill`，两个 CLI 测试在停止软件时失败（`Access denied`，退出码 1）。测试软件自行退出后已清理两个残留的空临时目录。获准在沙箱外重跑同一命令，退出码 0。

```text
test 前台启动时输入输出照常传递 ... ok
test 捕获输出启动常驻软件立即返回 ... ok
test 经cmd管道启动也立即返回 ... ok
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 32 filtered out; finished in 0.69s

test 软件还在运行时断开立即读到结束 ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 15 filtered out; finished in 0.44s

test tests::清理后子进程拿不到管道 ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s
```

整理旧测试并区分无效句柄与其他探测错误后，最终工作区验证如下。

| 命令 | 结果 |
|---|---|
| `cargo fmt --all`、`cargo fmt --all -- --check` | 均退出 0 |
| `cargo clippy --all-targets -- -D warnings` | 退出 0 |
| `cargo test --locked` | 退出 0，344 通过，0 失败，0 忽略 |
| `git diff --check` | 退出 0 |

```text
test 前台启动时输入输出照常传递 ... ok
test 后台启动和停止同步到列表和详情 ... ok
test 捕获输出启动常驻软件立即返回 ... ok
test 经cmd管道启动也立即返回 ... ok
test result: ok. 35 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.00s
test 软件还在运行时断开立即读到结束 ... ok
test result: ok. 16 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.09s
test tests::清理后子进程拿不到管道 ... ok
```

## 风险与未验证项

- 按规格只探测到 `0x4_0000`。超出上限的句柄不在覆盖范围内，未人为制造系统调用失败。
- 只在 Windows 上实测。未在非 Windows 平台或交互式真控制台运行，未逐个复测各类脚本宿主及 `aineo open`。
- 工作区安装测试输出过 `unable to set SO_KEEPALIVE on socket`，该组 21 项全部通过。
- `cargo xtask gate` 未运行，按分工由主会话执行。未改依赖、版本、桌面端或范围外文件，未提交或推送。

## 待确认术语 / 需要设计决策的问题

无。
