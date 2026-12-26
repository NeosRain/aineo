# bundled-args-match 交付报告

## 状态

完成。修复 issue #016，六个场景全部通过。仅修改任务指定的八个文件，未加依赖、改版本、提交或推送。

## 改动文件

- `crates/aineo-core/src/launch/matching.rs` 在没有脚本参数时收紧自带程序的匹配条件，提供共用的选项判断，移除 `ambiguous_interpreter`。
- `crates/aineo-core/src/launch.rs` 新增三项查询和停止测试，覆盖误停、正确模块和只写选项的自带程序。
- `crates/aineo-core/src/toggle.rs` 新增临时自带程序的测试辅助函数和按模块开关后台任务的测试。
- `crates/aineo-core/src/check.rs` 接收解释器名单，分别报告缺少识别参数和脚本文件不存在，保留文件访问错误的原因。
- `crates/aineo-core/src/check/tests.rs` 调整共用程序测试，单独验证缺失脚本的位置、参数保密和补齐文件后的结果。
- `docs/manifest.md` 说明自带程序只看路径的条件、逐项前缀匹配和进程开关的模块写法。
- `docs/integration.md` 在开关表格和体检说明中补充 `-m` 加模块名的写法。
- `openspec/changes/bundled-args-match/report.md` 记录本次决定、验证输出和边界。

## 关键决定与理由

- 沿用 ADR-0005。无脚本参数时，只有自带程序且清单全是选项才放宽匹配。其他情况逐项核对清单参数前缀，允许进程多带尾参，无法核对就排除。这样 `tools.ab` 不会匹配 `tools.a`。入口和开关共用这一判断，均不查解释器名单。
- 按 ADR-0009，仅体检使用解释器名单。跳过选项和无关扩展名，只检查第一个具备指定脚本扩展名的参数。相对路径从 `run.cwd` 解析。文件缺失、路径指向目录和访问失败分别提示，结果只定位到 `run.args` 或 `toggle.<id>`，不回显参数。沿用入口的开关仍不重复报告。
- 保留 PID 识别、无参数匹配、已有脚本参数匹配和开关省略 `process_args` 时的行为。未改 issue #004、#014 的识别测试。

## 测试

新增五个测试，按规格调整一个体检测试。均使用自动清理的临时目录和假 Host。覆盖精确模块名和额外尾参、命令行不可读、Windows 的 `/` 选项、大小写混合的脚本扩展名，以及选项中包含脚本扩展名的情况。

红绿使用同一命令。

```console
cargo test -p aineo-core --lib -- 自带解释器 清单只写选项 共用程序没写明脚本必须改 参数里的脚本文件不在必须改
```

### 红

首次运行退出码 1。场景 3 原本就通过。场景 1 的 PID 1 对应无关脚本，停止后只剩 PID 2、3、4，直接复现了误停。以下为原始输出节选。

```text
running 6 tests
test toggle::tests::开关按模块识别自带解释器 ... FAILED
test check::tests::共用程序没写明脚本必须改 ... FAILED
test launch::tests::自带解释器认得自己的模块 ... FAILED
test check::tests::参数里的脚本文件不在必须改 ... FAILED
test launch::tests::自带解释器不认别的脚本和模块 ... FAILED
test launch::tests::清单只写选项的自带程序照旧只看程序 ... ok

---- toggle::tests::开关按模块识别自带解释器 stdout ----
assertion `left == right` failed
  left: "on"
 right: "off"

---- check::tests::共用程序没写明脚本必须改 stdout ----
assertion `left == right` failed
  left: ["run.args"]
 right: []

---- launch::tests::自带解释器认得自己的模块 stdout ----
assertion `left == right` failed
  left: Running { pid: 1, started_at: 1, external: true }
 right: Running { pid: 2, started_at: 2, external: true }

---- check::tests::参数里的脚本文件不在必须改 stdout ----
assertion failed: finding.problem.contains("脚本文件不存在")

---- launch::tests::自带解释器不认别的脚本和模块 stdout ----
assertion `left == right` failed
  left: [2, 3, 4]
 right: [1, 2, 3, 4]

test result: FAILED. 1 passed; 5 failed; 0 ignored; 0 measured; 255 filtered out; finished in 0.02s
```

### 绿

修正共用匹配逻辑后，场景 1 至 4 一起通过（退出码 0）。移入解释器名单并改为检查选项后，场景 5 通过，场景 6 仍因缺少两个位置而失败（退出码 1）。补上脚本文件检查后，六个场景通过（退出码 0）。

```text
running 6 tests
test launch::tests::自带解释器不认别的脚本和模块 ... ok
test toggle::tests::开关按模块识别自带解释器 ... ok
test check::tests::参数里的脚本文件不在必须改 ... ok
test check::tests::共用程序没写明脚本必须改 ... ok
test launch::tests::自带解释器认得自己的模块 ... ok
test launch::tests::清单只写选项的自带程序照旧只看程序 ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 255 filtered out; finished in 0.03s
```

### 工作区验证

- `cargo fmt --all`、`cargo fmt --all --check`、`git diff --check` 均退出 0。
- `cargo test` 退出 0，各组共 365 项通过，0 失败，0 忽略。安装测试期间有 `unable to set SO_KEEPALIVE on socket: Input/output error` 提示，该组 21 项全部通过。
- `cargo clippy --all-targets -- -D warnings` 退出 0。
- 首次通过 PowerShell 管道筛选输出时，沙箱拒绝了管道访问。上面的测试和 Clippy 结果来自之后直接运行的命令。

## 风险与未验证项

- 清单写有独立参数值（例如 `--port 8080`）且没有脚本参数时，双击启动缺少对应参数或读不到命令行会显示未运行。这是规格接受的取舍，避免误停其他进程。
- 本次回归场景未启动真实软件。未做非 Windows 平台验证。`cargo xtask gate` 按分工由主会话运行。

## 待确认术语 / 需要设计决策的问题

无。
