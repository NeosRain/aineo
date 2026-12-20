# update-check 交付报告

## 状态

完成。九个场景均已通过。工作区全量 Rust 测试有 3 项既有用例因 Windows 拒绝执行 `taskkill` 而失败，门禁由主会话执行。未提交、推送、改版本、加依赖或改动 `install.ps1`。

## 改动文件

| 文件 | 说明 |
| --- | --- |
| `crates/aineo-core/src/lib.rs` | 导出更新检查和自我更新模块。 |
| `crates/aineo-core/src/install.rs` | 开放现有 Release 查询的标签信息，复用软件更新判断。 |
| `crates/aineo-core/src/updates.rs` | 生成报告，按本地日期复用缓存，按软件保留离线结果。 |
| `crates/aineo-core/src/updates/tests.rs` | 用本机 HTTP 服务覆盖版本、请求计数、跨日、离线和已更新项目。 |
| `crates/aineo-core/src/prefs.rs` | 默认开启每日检查，保存开关时保留原有字段与注释，并增加持久化测试。 |
| `crates/aineo-core/src/self_update.rs` | 确定当前程序目录，启动助手并提供一次性结果读取。 |
| `crates/aineo-core/src/self_update/helper.rs` | 内置安装脚本，独占创建临时脚本并启动无窗口的独立 PowerShell 进程组。 |
| `crates/aineo-core/src/self_update/helper.ps1` | 等待同目录的程序退出，调用内置安装脚本，写结果并按需重开桌面。 |
| `crates/aineo-core/src/tray.rs` | 生成有更新时的托盘文案。 |
| `crates/aineo-core/src/tray/tests.rs` | 验证更新数文案和零项隐藏。 |
| `crates/aineo-cli/src/main.rs` | 添加偏好开关、`outdated` 与 `self-update`。 |
| `crates/aineo-cli/tests/cli.rs` | 验证 JSON 列表和命令行开关。 |
| `crates/aineo-cli/tests/self_update.rs` | 用临时进程和本地包验证等待、替换、结果消费及校验失败。 |
| `crates/aineo-mcp/src/lib.rs` | 新增只读工具 `check_updates(refresh?)`。 |
| `crates/aineo-cli/tests/mcp.rs` | 范围外小改，依据 proposal 第 6 项把工具数从 32 调到 33，并检查新工具的只读标记。 |
| `apps/desktop/src-tauri/src/main.rs` | 提供后台检查、开关、结果读取和自我更新命令，助手启动成功后才退出桌面。 |
| `apps/desktop/src-tauri/src/tray.rs` | 在原生菜单顶部显示总数，点击打开主窗口。 |
| `apps/desktop/src/App.tsx` | 接入启动检查、结果提示、列表标记和设置页「关于」。 |
| `apps/desktop/src/Detail.tsx` | 为可更新的软件显示目标版本按钮，调用已有更新操作。 |
| `apps/desktop/src/i18n.ts` | 集中新增界面文案。 |
| `apps/desktop/src/model/updates.ts` | 按软件 ID 和当前版本匹配更新并生成结果提示。 |
| `apps/desktop/src/model/updates.test.ts` | 验证标记匹配和成功、失败文案。 |
| `docs/install.md` | 说明检查频率、命令、离线行为和自我更新步骤。 |
| `openspec/changes/update-check/report.md` | 记录交付内容与验证结果。 |

## 关键决定与理由

- GitHub Release 软件沿用安装模块的标签差异判断。aineo 去掉前缀 `v` 后逐段比较数字。其他来源不发请求。
- 同一天的失败检查也缓存，可手动强制刷新。单个仓库失败只沿用该项上次结果。读取时核对本地版本，避免已升级或卸载的项目继续显示。关闭自动检查只禁止启动联网，仍可查看缓存和手动检查。
- 保持不带参数的 `prefs` 输出和原有托盘软件数组格式。新开关仅在指定时回显，更新总数由原生菜单单独显示。
- 数据根目录与程序目录可分开。助手和结果放在根目录的 `cache/`，替换目标固定为当前可执行文件所在目录。线上从同一 Release 资产确定版本和压缩包地址，交给内置脚本执行 `-SkipSetup`、SHA256 校验及替换。测试通过同一助手的本地来源参数隔离网络，不开放运行时来源配置。
- Windows PowerShell 5.1 将 `File.Replace` 的空备份名绑定为空路径。改为新结果写完并关闭后，删除旧提示并移动新文件。补测覆盖已有未读结果的情况。

## 测试

### 红

首次失败摘录，省略机器路径和重复诊断。核心、助手和前端先因实现缺失而失败，CLI 与 MCP 断言实际行为失败。

```text
error[E0425]: cannot find function `check` in this scope
error[E0609]: no field `auto_update_check` on type `Prefs`
error[E0425]: cannot find function `set_auto_update_check` in this scope
error[E0425]: cannot find function `update_label` in this scope
error[E0425]: cannot find function `newer` in this scope
error: could not compile `aineo-core` (lib test) due to 17 previous errors; 1 warning emitted
error: couldn't find file `crates\aineo-cli\tests\..\..\aineo-core\src\self_update\helper.rs`
列出可更新软件 --- FAILED
命令参数错误：error: unrecognized subcommand 'outdated'
列出全部工具 --- FAILED
  left: 32
 right: 33
FAIL  src/model/updates.test.ts [ src/model/updates.test.ts ]
Error: Cannot find module './updates'
```

补测已有旧提示时复现的失败如下。

```text
test 等待退出后替换 ... FAILED
assertion `left == right` failed: {"ok":false,"error":"上次失败","time":"2025-01-01"}
  left: Bool(false)
 right: true
```

### 绿

`cargo test -p aineo-core --lib -- updates::tests 自动检查更新偏好 托盘显示更新数` 和 `cargo test -p aineo-cli --test cli --test self_update --test mcp -- 列出可更新软件 命令行开关自动检查更新 列出全部工具 等待退出后替换 失败保留旧版并记原因` 均退出 0。摘录如下。

```text
test tray::tests::托盘显示更新数 ... ok
test updates::tests::版本比较 ... ok
test prefs::tests::自动检查更新偏好 ... ok
test updates::tests::断网保留上次结果 ... ok
test updates::tests::跨日后重新检查 ... ok
test updates::tests::已更新的软件不再标记 ... ok
test updates::tests::列出可更新项 ... ok
test updates::tests::每天只查一次 ... ok
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 173 filtered out; finished in 0.15s
test 命令行开关自动检查更新 ... ok
test 列出可更新软件 ... ok
test 列出全部工具 ... ok
test 失败保留旧版并记原因 ... ok
test 等待退出后替换 ... ok
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.22s
```

前端使用 `node node_modules/vitest/vitest.mjs run --pool=threads --maxWorkers=2`，默认进程池在沙箱内报 `spawn EPERM`。线程池、`tsc --noEmit` 和 Vite 生产构建均退出 0。另用本机地址及临时缓存完成 MCP 标准输入输出调用，退出 0。

```text
Test Files  10 passed (10)
     Tests  34 passed (34)
check_updates {} latest 0.1.10 offline False
check_updates {'refresh': True} latest 0.1.10 offline True
```

`cargo fmt --all`、`cargo fmt --all -- --check`、`cargo clippy --all-targets -- -D warnings`、`git diff --check` 均退出 0。

## 风险与未验证项

- `cargo test` 退出 101。`cargo test --no-fail-fast -q` 退出 1，270 项通过，3 项失败。CLI「后台启动和停止同步到列表和详情」、MCP「启动读日志再停止」、core「停止运行中的软件」均报 `taskkill exit code: 1 ERROR: Access denied`。沙箱外重跑的审批请求失败。未改动这些用例的停止逻辑。仅跳过上述三项后，`cargo test -q` 退出 0，剩余 270 项全部通过。
- 按分工未运行 `cargo xtask gate`。未访问真实 GitHub，未替换真实程序，未实测桌面退出后重开、等待满 60 秒或原生托盘交互。Vite 提示主包最小化后为 562.95 kB，超过 500 kB 的提示阈值。
- 首次额外 MCP 验证时，Python 创建的一个空临时目录被拒绝访问，清理审批请求失败。后续成功验证的临时目录已清理。

## 待确认术语 / 需要设计决策的问题

无。
