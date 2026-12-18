# launch：启动、运行状态、停止

用户已批准，直接开工。上一单 registry 做得很扎实——删除前逐层检查联接、清单最后删保证可重试，这种分寸正是我们要的，这单照这个水准来。

## 背景（已核实的事实）

- registry 已合入：`Manifest.run { program, args, cwd }`，`cwd` 可以是绝对路径或相对软件文件夹；`registry::info(home, id)` 取软件。
- 用户的软件有 exe、`python xxx.py`、`npm run dev` 三类；Windows 上 `npm` 实际是 `npm.cmd`，`std::process::Command` 不会自己补 `.cmd`。
- GUI（docs/design/gui.md）要显示「运行中」并能「停止」，Agent 以后要能读日志，所以本单一起做运行状态和停止。

## 要做

- `crates/aineo-core/src/launch.rs`：
  - `pub fn launch(home, id, mode: Mode) -> Result<Launched>`，`Mode::Detached`（默认）/ `Mode::Wait`。
  - 解析程序：`program` 是相对路径且在 `cwd` 下存在 → 用该文件；否则用 `which` 按 PATH + PATHEXT 找（能找到 `npm.cmd`）。找不到时报出缺的程序名或完整路径。
  - Detached：stdout + stderr 写 `apps/<id>/logs/latest.log`（启动前把旧的改名 `previous.log`），Windows 加 `CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP`，立即返回；写 `apps/<id>/logs/run.json`：`{ "pid", "started_at"(unix 秒), "program" }`。
  - Wait：继承终端输入输出，等结束，返回退出码；不写 run.json。
  - 已在运行时拒绝启动，提示「已经在运行（pid N）」。
- `pub fn status(home, id) -> RunState { Running { pid, started_at } | Stopped }`：读 run.json，用 `sysinfo` 确认该 pid 存在且进程启动时间与 started_at 相差不超过 5 秒（防 pid 复用）；不在运行就删掉过期的 run.json。
- `pub fn stop(home, id) -> Result<()>`：Windows 用 `taskkill /T /F /PID` 结束整棵进程树，其他平台结束该 pid；之后删 run.json。没在运行就报「没有在运行」。
- 测试用被启动程序：`crates/aineo-core/src/bin/aineo-test-app.rs`（仅测试用）：打印工作目录和参数，`--sleep 秒` 睡眠，`--exit N` 以 N 退出。集成测试放 `crates/aineo-core/tests/launch.rs`，用 `env!("CARGO_BIN_EXE_aineo-test-app")`。
- CLI：`aineo run <id> [--wait]`（`--wait` 时 aineo 退出码 = 软件退出码）、`aineo stop <id>`；`list` 人读格式在运行中的软件后标「运行中」，`list --json` / `info --json` 每项加 `"running": bool`。

## 不做

GUI、快捷面板、日志轮转保留多份、环境自动配置（Python / Node 由用户自备）、多开。

## 场景清单

- 场景 12：启动一个 exe 软件，立即返回，输出写进 apps/<id>/logs/latest.log → `tests/launch.rs::启动后立即返回且输出写进日志`
- 场景 13：入口是带参数的命令，启动，在清单的工作目录里执行并收到参数 → `tests/launch.rs::命令入口在工作目录里带参数执行`
- 场景 14：加 --wait 启动，输出直接显示，退出码跟随软件 → `crates/aineo-cli/tests/cli.rs::加wait时退出码跟随软件`
- 场景 15：启动不存在的 ID，提示没有这个软件，退出码非 0 → `crates/aineo-cli/tests/cli.rs::启动不存在的软件报错`
- 场景 16：原地登记的入口文件已被删除，启动，报出缺的路径 → `tests/launch.rs::入口文件不存在时报出路径`
- 场景 16a：软件在后台运行，查状态，显示运行中；它自己退出后显示未运行 → `tests/launch.rs::运行状态随进程退出而变化`
- 场景 16b：软件正在运行，停止，进程结束、状态变未运行；再停止一次提示没有在运行 → `tests/launch.rs::停止运行中的软件`
- 场景 16c：软件已在运行，再启动，拒绝并提示已在运行 → `tests/launch.rs::已在运行时不重复启动`
- 场景 16d：程序名是 PATH 里的 .cmd 脚本（Windows），启动，能找到并运行 → `tests/launch.rs::能启动path里的cmd脚本`（`#[cfg(windows)]`，用临时目录里的 .cmd 并把该目录加进子进程 PATH）

## 依赖

主会话已加：`sysinfo`、`which`（core）。

## 决策

- 默认后台启动 + 日志文件，`--wait` 前台（Q4）。
- 不允许多开：多数 AI 工具会占端口，多开只会报端口冲突；以后需要再加 `--new`。
- 用 taskkill 结束进程树而不是 Job Object：工作区禁止 unsafe，taskkill 是系统自带工具。
