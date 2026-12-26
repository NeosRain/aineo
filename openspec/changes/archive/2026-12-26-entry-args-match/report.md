# entry-args-match 交付报告（issue #014）

## 状态

完成。规格 10 个场景及补充场景全部通过，工作区测试通过。门禁由主会话运行。

## 改动文件

- `crates/aineo-core/src/launch.rs` 在外部状态和停止前过滤候选，保留最早启动优先，新增 8 个入口场景。
- `crates/aineo-core/src/launch/matching.rs` 集中核对路径、脚本参数、尾参、软件自带程序和外部程序参数前缀。
- `crates/aineo-core/src/toggle.rs` 合并 Host 查询接口，统一开关状态、设置重启判断和启停的匹配逻辑，扩充假 Host 和 3 个开关场景。
- `crates/aineo-core/src/toggle/system.rs` 先按程序筛选，再仅为候选 PID 刷新命令行和工作目录，并复核程序路径。
- `crates/aineo-core/src/manifest.rs` 增加可选字符串数组 `process_args`，拒绝未指定 `process` 却声明参数的清单。
- `docs/manifest.md` 说明识别顺序、兼容性和进程开关示例。
- `docs/integration.md` 提醒共用解释器必须写明脚本参数。
- `openspec/changes/entry-args-match/report.md` 记录实现、测试和未验证项。

## 关键决定与理由

- Host 提供候选事实，参数用原生字符串保存，去掉程序名，并区分命令行不可读与参数为空。外部查询始终要求完整路径。仅无参数的进程开关允许按名称兜底。
- 识别脚本时只看第一个已存在的普通文件，按双方各自工作目录解析。无法判断前面的相对路径是否为脚本时，保守排除该进程，避免把后面的文件参数误认成脚本。文件访问被拒会报错，错误只带软件和程序路径，避免泄露参数。
- 开关明确指向同一程序时仍用 `run.args`。指向其他程序时展开 `process_args` 中的路径变量。用可选数组区分省略和显式空数组，保证只声明空数组也校验失败。
- 真实进程测试只使用唯一临时目录内的解释器副本和自建脚本。脚本通过标准输出确认就绪，再等标准输入。结束时关闭输入、等待子进程退出，断言失败也会清理。未操作本机已登记的软件。
- 保留 `logs/run.json` 和 Windows 系统目录排除规则。未改旧测试期望、依赖或版本，未改范围外源码。

## 测试

覆盖规格 10 个场景，另补「只有无参数开关能按进程名匹配」。同时核对不同脚本尾参、多个匹配取最早、无工作目录时的绝对路径，以及显式同一入口优先使用 `run.args`。

### 红

首次执行 `cargo test -p aineo-core --lib -- launch::tests:: toggle::tests::`，退出码 1。假 Host 已能返回命令行，判断仍只看程序。以下为原始输出节选。

```text
---- launch::tests::同一解释器跑别的脚本不算运行中 stdout ----
assertion `left == right` failed
  left: Running { pid: 1, started_at: 1, external: true }
 right: Stopped

---- toggle::tests::进程开关可声明参数 stdout ----
assertion `left == right` failed
  left: []
 right: [1]

---- launch::tests::真实进程按脚本区分 stdout ----
assertion `left == right` failed
  left: Running { pid: 61368, started_at: 1798113316, external: true }
 right: Stopped

failures:
    launch::tests::共用解释器时只停止自己的脚本
    launch::tests::同一解释器跑别的脚本不算运行中
    launch::tests::按模块启动时核对模块名
    launch::tests::真实进程按脚本区分
    launch::tests::脚本作为别人的参数不算运行中
    launch::tests::读不到命令行时判为未运行
    toggle::tests::进程开关只认自己的脚本
    toggle::tests::进程开关可声明参数

test result: FAILED. 19 passed; 8 failed; 0 ignored; 0 measured; 199 filtered out; finished in 0.14s
```

### 绿

整理后执行同一命令，退出码 0。以下为新增场景和汇总输出。

```text
test launch::tests::自带程序不带参数启动仍算运行中 ... ok
test launch::tests::同一脚本的不同写法仍能识别 ... ok
test launch::tests::读不到命令行时判为未运行 ... ok
test launch::tests::脚本作为别人的参数不算运行中 ... ok
test launch::tests::同一解释器跑别的脚本不算运行中 ... ok
test launch::tests::按模块启动时核对模块名 ... ok
test launch::tests::共用解释器时只停止自己的脚本 ... ok
test toggle::tests::只有无参数开关能按进程名匹配 ... ok
test toggle::tests::进程开关可声明参数 ... ok
test toggle::tests::进程开关只认自己的脚本 ... ok
test launch::tests::真实进程按脚本区分 ... ok
test result: ok. 28 passed; 0 failed; 0 ignored; 0 measured; 199 filtered out; finished in 0.94s
```

| 检查 | 结果 | 退出码 |
|---|---|---|
| `cargo fmt --all`、`cargo fmt --all -- --check` | 格式化完成，复查通过 | 0 |
| `cargo clippy --all-targets -- -D warnings` | 通过 | 0 |
| `cargo test -q -- --test-threads=1` | 工作区 323 项通过 | 0 |
| `cargo test -q` | 默认并发复验 323 项通过 | 0 |
| `git diff --check` | 通过 | 0 |

## 风险与未验证项

- 沙箱内 Windows 的 `taskkill` 返回拒绝访问。获准在沙箱外执行后，真实进程测试通过。工作区第一次在沙箱外运行时，既有 CLI 用例「后台启动和停止同步到列表和详情」在停止时报告找不到进程。该用例使用 5 秒后自行退出的进程，未修改用例。之后串行和默认并发均通过。工作区测试期间有 `SO_KEEPALIVE` 提示，相关测试全部通过。
- 脚本识别依赖文件仍然存在。若脚本已移除，按规格进入无脚本参数规则。开关指向另一共用解释器却省略参数时仍只看程序，已在文档提醒。
- 在 Windows 验证。高权限进程读不到命令行或工作目录的场景由假 Host 覆盖，未对真实高权限进程执行停止。未运行其他操作系统的测试。按分工未运行 `cargo xtask gate`，未提交、推送或修改 `docs/BUGS.md`。

## 待确认术语 / 需要设计决策的问题

无。沿用本次规格的「脚本参数」（`script`）。

## 主会话审查补充

- 其他进程的脚本路径访问出错时改为不匹配，不再让本软件的状态查询失败（场景 11）。
- 写了 `process_args` 就按它核对，与入口同一个 exe 时也一样（场景 12），规格第 2、4 条已同步。
- 红：只加测试时 28 通过、2 失败（场景 11 报「无法核对软件「demo」的脚本参数：函数不正确。 (os error 1)」，场景 12 期望 off 实得 on）。绿：改完实现后 30 项全部通过。
