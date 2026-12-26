# hotkey-owner 实现报告

## 状态

**完成**。DeepSeek 写初稿（沙箱跑不了命令，从未编译），主会话编译、测试、审查后修正。

## 改动文件

- `crates/aineo-handles/src/hotkey.rs`、`lib.rs`：试注册探测。
- `crates/aineo-core/src/hotkeys/owner.rs`：占用者状态机与 `hotkeys.json`。
- `crates/aineo-core/src/hotkeys/system.rs`：真实探测、进程表、桌面后台线程。
- `crates/aineo-core/src/hotkeys.rs`：外部占用、Windows 保留、可替换的探测。
- `crates/aineo-core/src/launch.rs`：`entry_path` 改为 crate 内可见（规格外，用来把占用者对应到 aineo 软件）。
- `crates/aineo-cli/src/main.rs`、`tests/cli.rs`：文本列表显示外部占用者；测试只看样例自己的行，并换成少见组合，不再受本机占用影响。
- `apps/desktop/src-tauri/src/main.rs`：启动后台线程。
- `docs/integration.md`：占用者识别。

## 审查时修正

- 认定过的软件重新打开会退回「可能」，现在仍算确定。
- aineo 重开时，暂时没被占用的组合记录会丢，现在保留。
- 软件先放开快捷键、几秒后才退出，原来认不出，现在等 5 秒。
- 首次观察原来按启动时间猜，真机上把刚启动的 `node.exe` 列成全部组合的候选；现在不猜。
- 排除到只剩一个候选原来算确定，现在仍是「可能」，占用者也许是更早打开的软件。
- 两处同时扫描会把对方的试注册当成占用，现在同进程排队，命中的再试一次。
- 保留组合判得太宽（`Shift+F12`、`Ctrl+Alt+空格` 等），现在只算 Windows 真正保留的。
- 占用记录没变时不再重复写文件。
- `Row` 增加 `multiple`（能否设多组），页面编辑要用。

## 测试

规格 10 个场景，加坏文件、软件名映射、重新打开、先释放后退出、首次观察、排除后仍可能、并发探测。

## 真机

- `aineo hotkeys`（调试版）约 0.3 秒列出 13 个外部占用。
- 临时程序占住 `Ctrl+Alt+Shift+F23`：占用中标可能，退出后认定，再次打开仍认定。
- 后台监控 36 秒用 CPU 0.5 秒（约单核 1.4%），内存 9 MB。

## 已知限制

- aineo 打开前就在运行的软件，要等它退出一次才认得出。
- 占用者是后台服务或以解释器运行时，只显示程序文件名。
