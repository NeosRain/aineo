# elevated-stop 交付报告（issue #018）

## 状态

完成。规格 10 项和补充 2 项均通过，工作区最终 391 项通过。未改范围外文件、依赖、版本号、清单格式或旧测试期望，未提交或推送。

## 改动文件

| 文件 | 说明 |
| --- | --- |
| `crates/aineo-core/src/launch/handoff.rs` | 在软件的 `logs/` 下交接请求和结果，处理互斥、编号校验、过期、超时和清理。 |
| `crates/aineo-core/src/launch.rs` | 后台启动和停止共用交接判断，分离任务侧执行，统一停止失败提示，增加停止回归测试。 |
| `crates/aineo-core/src/launch/matching.rs` | 主程序的命令行不可读时，按入口和有效运行记录核对候选进程。 |
| `crates/aineo-core/src/toggle.rs` | 进程开关及其回退经过交接，自启入口先消费请求，补充开关场景。 |
| `crates/aineo-core/src/toggle/system.rs` | 提供进程启动时间和直接后台启动能力，保留打开界面时的正常启动入口。 |
| `crates/aineo-core/src/toggle/task_host.rs` | 用临时软件文件夹和假 Host 模拟普通权限、任务侧和未回应等情况。 |
| `crates/aineo-core/src/migrate/autostart.rs` | 读取接管记录，核对最高权限标记和本软件的任务名。 |
| `crates/aineo-core/src/migrate/mod.rs` | 在核心库内导出任务判断函数。 |
| `docs/integration.md` | 说明接管后手动启停、开关、回退、权限和请求时限。 |
| `openspec/changes/elevated-stop/report.md` | 记录决定、入口清单和验证结果。 |

## 关键决定与理由

- 仅当接管记录的 `task.admin` 为真时才交接。任务名由登记的软件 ID 构造，与备份不符就报错。手动启停不依赖 `enabled`，前台运行保留原路径。
- 同一软件用 `request.lock` 互斥，第二个请求报忙。`exchange.lock` 只在交接文件的短操作中持有。调用方等待时不持有启动锁或迁移锁。复用原子写入，任务取走请求后执行，仅在同编号的结果文件仍存在时写回，防止超时后留下迟到结果。
- 请求只接受编号、时间、动作和可选的开关 ID。任务按当前清单重新识别进程，直接启停。普通权限看不到命令行时，仅主程序路径、参数与入口相符的开关可按运行记录补认，核对程序名、PID 和启动时间。任务侧停止还要核对实际路径和参数，防止有效 PID 指向其他模块。
- 维持组合开关原有顺序及逆序回退。任务触发失败或执行失败都不改走普通权限重试。停止被拒时保留系统错误原文，且不删除仍有效的运行记录。

## 入口清单

| 入口 | 核心路径 |
| --- | --- |
| 桌面 `main.rs`、托盘 `tray.rs` | 共用桌面 `api::launch / stop / set_toggle`，进入 `launch::launch / stop` 和 `toggle::set`。 |
| CLI `run / stop / toggle` | 同一组核心函数，`run --wait` 直接前台执行。 |
| MCP | 启动、停止、设置开关沿用同一组核心函数，无新增提权入口。 |
| 打开软件界面 | `ui::open` 在服务未运行时经 `SystemHost::launch` 进入 `launch::launch`。 |
| 核心判断 | `launch_with_host`、`stop_with_host`、`toggle::process` 共用 `launch::handoff::send`。 |
| 计划任务 | 现有 CLI `autostart` 调用 `toggle::autostart`，有请求就直接执行，无请求或过期则按原标记自启。 |

## 测试

新增规格中的 10 项，另加同一软件并发互斥、任务侧重新核对入口参数两项。无回应场景也覆盖了错误编号和任务触发失败。测试等待上限为 100 毫秒，正式路径为 15 秒。

### 红

首次运行命令为

```text
cargo test -p aineo-core --lib -- 接管的管理员软件 过期请求不影响开机自启 任务侧失败时开关保持原状 任务没有回应时报错并清理 任务侧只停开关指定的进程 读不到命令行时按运行记录识别 普通软件启停不经过任务 停止有记录的进程被拒提示需要管理员
```

退出码 1。以下摘录测试列表及汇总，省略含本机临时路径的失败堆栈。

```text
running 10 tests
test toggle::tests::过期请求不影响开机自启 ... FAILED
test toggle::tests::接管的管理员软件能关闭开关 ... FAILED
test toggle::tests::任务侧失败时开关保持原状 ... FAILED
test toggle::tests::读不到命令行时按运行记录识别 ... FAILED
test toggle::tests::任务没有回应时报错并清理 ... FAILED
test toggle::tests::接管的管理员软件由任务启动 ... FAILED
test launch::tests::停止有记录的进程被拒提示需要管理员 ... FAILED
test toggle::tests::任务侧只停开关指定的进程 ... FAILED
test launch::tests::停止接管的管理员软件不关自启 ... FAILED
test toggle::tests::普通软件启停不经过任务 ... ok

test result: FAILED. 1 passed; 9 failed; 0 ignored; 0 measured; 274 filtered out; finished in 0.10s
```

补测发现仅核对 PID 和启动时间会误认其他模块，修复前输出如下。

```text
test launch::tests::任务侧停止时重新核对入口参数 ... FAILED
assertion failed: stop_with_host(&m.home, &m, "demo").is_err()
```

### 绿

在上述筛选命令末尾追加 `同一软件并发启停不覆盖请求 任务侧停止时重新核对入口参数`，退出码 0。

```text
running 12 tests
test launch::tests::停止有记录的进程被拒提示需要管理员 ... ok
test toggle::tests::过期请求不影响开机自启 ... ok
test launch::tests::停止接管的管理员软件不关自启 ... ok
test launch::tests::任务侧停止时重新核对入口参数 ... ok
test toggle::tests::接管的管理员软件能关闭开关 ... ok
test toggle::tests::任务侧失败时开关保持原状 ... ok
test toggle::tests::同一软件并发启停不覆盖请求 ... ok
test toggle::tests::任务侧只停开关指定的进程 ... ok
test toggle::tests::普通软件启停不经过任务 ... ok
test toggle::tests::读不到命令行时按运行记录识别 ... ok
test toggle::tests::接管的管理员软件由任务启动 ... ok
test toggle::tests::任务没有回应时报错并清理 ... ok

test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 274 filtered out; finished in 0.57s
```

| 检查 | 结果 |
| --- | --- |
| `cargo fmt --all`、`cargo fmt --all -- --check`、`git diff --check` | 退出码 0 |
| `cargo clippy --all-targets -- -D warnings` | 修正一处多余借用后退出码 0 |
| `cargo test` | 沙箱内退出码 1，原有 3 个 CLI 测试在停止临时进程时收到 `taskkill` 拒绝访问。沙箱外这 3 项通过，另有 `git来源更新拉取新提交` 在本机临时仓库拉取时失败，退出码 1。 |
| `cargo test --no-fail-fast` | 沙箱外全量复跑，退出码 0，合计 391 项通过，0 项失败，包含上次失败的 Git 更新测试。 |

## 风险与未验证项

- 任务交接用假 Host 验证。未运行或改写真实计划任务，未接触实际安装目录。门禁 `cargo xtask gate` 和真机登录后停止、关闭开关、重新打开按分工由主会话验证。
- 15 秒超时只结束等待并清理本次交接文件。若任务已取走请求，超时无法撤销已执行的启停操作。
- 临时 Git 仓库的拉取失败在完整复跑时未复现，原因未确认。未改安装逻辑或放宽断言。

## 待确认术语 / 需要设计决策的问题

无。
