# mcp-server 交付报告

## 状态

部分完成。十个工具和动态模块已实现。场景 4 的停止步骤受 Windows 沙箱限制。

## 改动文件

- `crates/aineo-core/src/activity.rs` 新增动态记录、JSONL 追加和查询及两个单元测试。
- `crates/aineo-core/src/lib.rs` 只导出 activity 模块。
- `crates/aineo-mcp/src/lib.rs` 实现 stdio 服务、十个工具、参数 schema、操作提示和写操作动态。
- `crates/aineo-cli/src/main.rs` 新增 mcp 子命令，沿用原根目录解析。
- `crates/aineo-cli/tests/mcp.rs` 启动真实 CLI，按行验证握手和工具调用，并回收测试进程。
- `openspec/changes/mcp-server/report.md` 记录交付决定和验证结果。

## 关键决定与理由

- 使用缓存中的 rmcp 3.16.0 和 schemars。核心操作通过 spawn_blocking 执行，写操作与动态追加在同一任务中完成。追加失败时同时报告操作结果与记录错误，避免误判软件状态。
- action 使用工具名，actor 使用握手客户端名，空名回退为 mcp。登记和安装成功后取实际软件 ID，失败时保留调用方提供的 ID。只读操作不产生动态。
- 列表沿用 CLI 的 apps、errors 和 cwd，补充 description、tags。详情在清单顶层追加 running 和 logs。日志和动态直接返回 JSON 数组。核心错误保留中文原文，由 rmcp 标记为工具错误。
- 动态文件复用核心路径检查。按时间和行号倒序，只保留 limit 条有效记录。逐行解析字节，跳过坏 JSON 和无效 UTF-8，读写错误仍向上传递。

## 测试

覆盖规格七个场景，另测日志默认行数和上限，以及安装、更新失败与卸载成功的动态。测试使用独立临时目录，不访问外网。

### 红

`cargo test --offline -p aineo-cli --test mcp` 首次退出 1，输出节选

```text
命令参数错误：error: unrecognized subcommand 'mcp'
assertion `left != right` failed: initialize 未收到响应
test result: FAILED. 0 passed; 5 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.14s
```

`cargo test --offline -p aineo-core --lib activity::tests` 首次退出 1，输出节选

```text
error[E0425]: cannot find type `Record` in this scope
error[E0425]: cannot find function `recent` in this scope
error[E0425]: cannot find function `append` in this scope
error: could not compile `aineo-core` (lib test) due to 11 previous errors; 1 warning emitted
```

### 绿

`cargo test --offline -p aineo-core --lib activity::tests` 退出 0

```text
test activity::tests::动态文件有坏行时跳过 ... ok
test activity::tests::最近动态按时间倒序 ... ok
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 25 filtered out; finished in 0.05s
```

`cargo test --offline -p aineo-cli --test mcp -- --skip 启动读日志再停止` 退出 0

```text
test 列出全部工具 ... ok
test 操作失败返回工具错误且服务不中断 ... ok
test 安装更新失败和卸载成功都留下动态 ... ok
test 列出软件 ... ok
test 日志按行数限制读取 ... ok
test 登记软件并留下动态 ... ok
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 1 filtered out; finished in 0.13s
```

格式化后，`cargo fmt --all -- --check`、`git diff --check` 和 `cargo clippy --offline --workspace --all-targets -- -D warnings` 均退出 0。

### 完整验证

`cargo test --offline --workspace --no-fail-fast` 退出 1，73 项通过，3 项失败。新增的 9 项测试中 8 项通过。失败输出节选

```text
test 后台启动和停止同步到列表和详情 ... FAILED
test 启动读日志再停止 ... FAILED
test result: FAILED. 6 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 15.45s
test 停止运行中的软件 ... FAILED
error: 3 targets failed:
```

## 风险与未验证项

- 场景 4 已确认真实启动、日志 ready 和运行状态。停止调用返回 `taskkill exit code: 1 ERROR: Access denied`，未验证停止成功、停止后状态和成功动态。原有 CLI 和核心库的停止测试也失败。沙箱外复验的审批请求返回 `approval request failed`，未能执行。保留真实停止断言，测试清理时等待短时程序自行退出。结束后 Get-Process 未发现 aineo、aineo-test-app 或 powershell 进程。

- 没有访问真实 GitHub，未验证远程安装、更新成功路径。按分工由主会话运行 cargo xtask gate。

## 待确认术语 / 需要设计决策的问题

无。
