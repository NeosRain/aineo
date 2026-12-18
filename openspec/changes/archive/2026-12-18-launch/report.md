# launch 交付报告

**状态：部分完成。** 代码和场景测试已实现。Windows 工作区全量测试 42 项通过、2 项失败，均在执行 taskkill 时被拒绝访问。尚未通过场景 16b 验收。

## 改动文件

- `crates/aineo-core/src/launch.rs` 实现入口解析、前后台启动、日志轮转、运行记录、进程核验和停止。
- `crates/aineo-core/src/lib.rs` 导出 launch 模块。
- `crates/aineo-core/src/registry.rs` 将原有路径检查及错误构造函数开放到 crate 内部，供启动流程复用。
- `crates/aineo-core/src/bin/aineo-test-app.rs` 提供打印工作目录、参数和标准错误并支持睡眠、指定退出码的测试程序。
- `crates/aineo-core/tests/launch.rs` 覆盖核心场景及并发、过期记录和目录联接边界。
- `crates/aineo-cli/src/main.rs` 增加 run、stop 和列表、详情运行状态。
- `crates/aineo-cli/tests/cli.rs` 覆盖前台退出码、缺失 ID、状态展示、停止和损坏记录，按规格在既有 JSON 期望中补充 running。
- `openspec/changes/launch/report.md` 记录决定、测试输出和未验证项。

## 关键决定与理由

- 复用登记流程的逐层检查，拒绝经日志目录联接或文件链接读写外部数据。每个软件用 `logs/launch.lock` 协调并发调用，前台运行期间持锁，不写运行记录或输出日志。
- 后台运行记录保存清单中的程序名。查询及停止都用 sysinfo 校验 PID 和 5 秒时间差。停止失败保留记录并报错，避免把仍在运行的软件标为已停止。
- `status` 保持规格的两态返回值，出错时向标准错误输出诊断并返回 Stopped。另提供 `try_status`，供列表将错误按软件放入 errors。启动遇到损坏的记录时拒绝覆盖。
- Windows 使用系统目录中的 taskkill 执行 `/T /F /PID`。未添加只结束父进程的替代路径，以免留下子进程。
- 未增加依赖、修改版本、提交或推送。改动均在指定范围内。

## 测试

新增核心集成测试 11 项、CLI 集成测试 4 项。场景 12、13、14、15、16、16a、16c、16d 通过。补充覆盖日志轮转、并发启动、PID 时间不符、从未运行时停止、目录联接、损坏记录及 CLI 运行状态。

### 红

首次运行 `cargo test --offline -p aineo-core --test launch` 失败，输出节选如下。

```text
error[E0432]: unresolved import `aineo_core::launch`
error[E0599]: no method named `refresh_processes` found for enum `Result<T, E>` in the current scope
error: could not compile `aineo-core` (test "launch") due to 2 previous errors
```

按 sysinfo 0.40.5 的 API 修正测试中的 System::new() 返回值处理后，复跑退出码 101。

```text
error[E0432]: unresolved import `aineo_core::launch`
    |     ^^^^^^ could not find `launch` in `aineo_core`
error: could not compile `aineo-core` (test "launch") due to 1 previous error
```

首次运行 `cargo test --offline -p aineo-cli --test cli` 失败，输出节选如下。

```text
test 启动不存在的软件报错 ... FAILED
test list和info支持json输出 ... FAILED
test 加wait时退出码跟随软件 ... FAILED
test 后台启动和停止同步到列表和详情 ... FAILED
test result: FAILED. 2 passed; 4 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.57s
```

### 绿

`cargo fmt --all`、`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings` 和 `git diff --check` 均退出 0。

单独复测其余场景，`cargo test --workspace -- --skip 停止运行中的软件 --skip 后台启动和停止同步到列表和详情` 退出 0。以下为输出节选。

```text
test 启动不存在的软件报错 ... ok
test 加wait时退出码跟随软件 ... ok
test 运行记录损坏时列表保留软件并报告错误 ... ok
test list和info支持json输出 ... ok
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 1 filtered out; finished in 0.30s

test 入口文件不存在时报出路径 ... ok
test 启动时间不符时清理过期记录 ... ok
test 未启动过的软件不能停止 ... ok
test 能启动path里的cmd脚本 ... ok
test 命令入口在工作目录里带参数执行 ... ok
test 日志目录不能指向外部 ... ok
test 运行状态随进程退出而变化 ... ok
test 同时启动只能成功一次 ... ok
test 已在运行时不重复启动 ... ok
test 启动后立即返回且输出写进日志 ... ok
test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 1 filtered out; finished in 3.21s
```

### 全量结果

`cargo test --workspace --no-fail-fast` 退出 101。以下为失败输出节选，省略临时目录路径。

```text
test 后台启动和停止同步到列表和详情 ... FAILED
test result: FAILED. 6 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 6.30s
test 停止运行中的软件 ... FAILED
停止软件「demo」失败：taskkill exit code: 1 ERROR: Access denied
test result: FAILED. 10 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 4.17s
```

CLI 测试已通过停止前的人读列表和两处 JSON 运行标记断言。核心测试确认停止失败时记录仍在，随后等待测试进程自行退出。测试后用 Get-Process 核对 demo-entry、aineo-test-app、aineo 和 powershell，未发现残留进程。

## 风险与未验证项

- 沙箱中 taskkill 返回 Access denied。沙箱外复测的审批请求返回 `Rejected("approval request failed")`，未能执行。需在有权限的 Windows 环境复测进程树终止、成功后清理记录及再次停止。按分工由主会话运行 `cargo xtask gate`。
- Windows 实测 CLI 约 72 毫秒退出，但用管道捕获输出的调用方约 5.53 秒后才读到 EOF，与后台软件退出时间一致。当前 Rust 1.99.1 的 `CommandExt::inherit_handles(false)` 编译报 E0658，尚未解决管道句柄继承问题。测试分别等待 CLI 退出和管道关闭。
- 未运行非 Windows 平台测试。

## 待确认术语 / 需要设计决策的问题

无。
