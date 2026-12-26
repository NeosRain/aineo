# entry-args-match：入口靠参数区分时，识别和停止进程都核对命令行（issue #014）

用户已批准，直接开工。上一单 settings-write-guard 把校验收到核心一处，三个入口一起受益，这次照同样的思路把「这个进程是不是它」收到一处。

## 背景（已核实的事实）
- 入口程序可以是多个软件共用的解释器（`pythonw.exe`、`node.exe`、`AutoHotkey.exe`），脚本在 `run.args` 里。
- `launch::external_process` 和 `toggle.rs` 的 `running` / `status` / `process` 都经 `Host` 调 `matching_processes`，只比对 exe 路径。真机上未启动的软件因此显示 `running=true, external=true`；点停止会对无关软件 `taskkill /T`，关闭 process 开关会结束所有同解释器的进程。
- `sysinfo` 0.40 可用 `ProcessRefreshKind::with_cmd` / `with_cwd` 读命令行和工作目录。权限更高的进程读不到，结果为空。
- `logs/run.json` 的识别用 PID + 启动时间，不受影响，不改。

## 要做
1. `Host` 不再自己判断「是不是这个软件」，只按 exe 列出候选进程及其信息：PID、启动时间、命令行参数（不含第 0 个）、工作目录、exe 路径是否读到。原来的 `processes(exe) -> Vec<u32>` 与 `external_process(exe)` 合并成这一个方法。`SystemHost` 先按 exe 筛出候选，再只对候选读命令行和工作目录，避免每次查询都读全部进程的命令行。
2. 核心里写一个判断函数，`external_process`、`toggle::running`、`toggle::status`、`toggle::process` 全部走它。规则按顺序：
   - 入口没有参数 → 沿用现状，只看 exe。
   - 「脚本参数」= 参数中第一个指向已存在普通文件的（相对路径按各自的工作目录解析）。清单参数里有脚本 → 进程命令行的脚本参数必须是同一个文件（规范化后比较，Windows 不分大小写），且清单里脚本之后的参数是进程里脚本之后参数的前缀。脚本之前的解释器选项（如 `-X utf8`）不比较。
   - 清单参数里没有脚本，且 exe 在软件自己的文件夹内（`run.cwd`、本地来源的 `source.path`、软件文件夹之一）→ 沿用现状，只看 exe。双击启动时不带 `--minimized` 之类参数的软件仍能识别。
   - 清单参数里没有脚本，exe 在外面（如 `python -m 模块`）→ 进程参数必须以清单参数开头。
   - 需要核对参数而命令行读不到、相对脚本的工作目录读不到、其他进程的脚本路径访问出错 → 不算匹配，也不让本软件的查询失败。
3. 外部状态和停止仍只接受读到完整 exe 路径的候选；多个匹配时仍取最早启动的。process 开关对「没有参数」的入口保留按进程名兜底的旧行为。
4. `[[toggle]]` 的 process 控制：写了新增的可选字段 `process_args`（字符串数组，支持与 `process` 相同的路径变量）→ 按同一规则核对它，`process` 与入口是同一个 exe 时也一样。没写 `process_args` 时：未写 `process`，或 `process` 与入口是同一个 exe → 用 `run.args` 核对；`process` 指向别的程序 → 只看 exe。写了 `process_args` 却没写 `process` → 清单报错。
5. 文档：`docs/manifest.md` 写明识别规则；`docs/integration.md` 的 `[[toggle]]` 一行补 `process_args`，并提醒共用解释器必须写脚本参数。

## 不做
- 不按解释器文件名特判（python、node……）；不改 `run.json`；不改系统目录程序不匹配的规则；不改界面；不自动结束任何进程。
- 兼容性：旧清单无需修改。带文件参数的入口若被别的方式以不同脚本或参数启动，会从「运行中」变为「未运行」，这是有意的。

## 场景清单
测试通过 `try_status_with_host` / `stop_with_host` / `toggle::set` / `settings::describe_with_host` 观察，用能给出命令行的假 `Host`；都标 `issue #014`。
- 场景 1：入口是软件文件夹外的共用解释器加脚本，同一解释器只跑着别的脚本，状态为未运行，停止报「没有在运行」且那个进程没被结束 → `aineo_core::launch::tests::同一解释器跑别的脚本不算运行中`
- 场景 2：同一解释器同时跑着别的脚本（启动更早）和本软件的脚本，识别到本软件的 PID，停止只结束它 → `aineo_core::launch::tests::共用解释器时只停止自己的脚本`
- 场景 3：进程用相对路径、不同大小写或斜杠、额外的解释器选项和尾随参数启动同一脚本，仍算运行中（大小写和反斜杠只在 Windows 上断言） → `aineo_core::launch::tests::同一脚本的不同写法仍能识别`
- 场景 4：读不到命令行，或脚本是相对路径而读不到工作目录，判为未运行 → `aineo_core::launch::tests::读不到命令行时判为未运行`
- 场景 5：别的脚本把本软件的脚本当作参数（如编辑器打开它），不算运行中 → `aineo_core::launch::tests::脚本作为别人的参数不算运行中`
- 场景 6：入口 `args = ["--minimized"]` 且 exe 在软件自己的文件夹里，进程不带参数启动，仍算运行中 → `aineo_core::launch::tests::自带程序不带参数启动仍算运行中`
- 场景 7：入口是外部解释器 `-m 模块`，跑别的模块不算，跑同一模块算 → `aineo_core::launch::tests::按模块启动时核对模块名`
- 场景 8：process 开关的入口是共用解释器，只有别的脚本在跑，开关为关；本软件和别的脚本都在跑，关开关只结束本软件的 → `aineo_core::toggle::tests::进程开关只认自己的脚本`
- 场景 9：`process` 指向另一个共用解释器并写了 `process_args`，按它核对；只写 `process_args` 清单报错 → `aineo_core::toggle::tests::进程开关可声明参数`
- 场景 10（仅 Windows，真实进程）：把 `cmd.exe` 复制到临时目录当共用解释器，跑一个自建的 `other.cmd`，入口为 `main.cmd` 的软件未运行；再跑 `main.cmd` 后识别为运行中，停止后 `other.cmd` 仍活着。测试只结束自己启动的进程，失败时也要清理 → `aineo_core::launch::tests::真实进程按脚本区分`
- 场景 11（仅 Windows）：同一解释器的其他进程带着访问不了的路径，本软件状态照常给出，也不把它认成自己 → `aineo_core::launch::tests::别人的进程核对不了时不影响本软件`
- 场景 12：入口拉起后台服务后退出，开关的 `process` 与入口是同一个解释器、`process_args` 指向服务脚本，只识别和停止服务 → `aineo_core::toggle::tests::同一解释器的开关可指定另一个脚本`

场景 11、12 是主会话审查时补的。11 是实现缺口：一个无关进程的参数带 `nul` 就会让本软件的状态查询报错。12 是原规格缺口：`process` 与入口是同一个 exe 时忽略 `process_args`，入口和服务共用解释器的软件就没法单独管服务。

## 决策
- 用「参数里第一个存在的文件」判断脚本，不维护解释器名单：名单永远不全，漏一个就会误停别人的软件。
- 拿不准时判为未运行：误判为未运行最多多开一次，误判为运行中会让用户启动不了，还可能结束无关软件。
- 判断放在核心而不是 `Host`：假 `Host` 只提供事实，测试才能覆盖真正的判断。

## 术语
| 术语 | 含义 | 代码里叫 | 别名/不要说 |
|---|---|---|---|
| 脚本参数 | 入口参数中第一个指向已存在文件的参数，用来区分共用同一解释器的软件 | `script` | |
