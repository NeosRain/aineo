# one-line-install 交付报告

## 状态

实现完成。14 个场景由 20 条新增测试覆盖，全部通过。Windows x64 发布包已在本地构建，并在临时目录用 `-SkipSetup` 验证。全量验收尚未通过，3 条已有测试因 `taskkill` 被拒绝而失败，正式门禁由主会话执行。

## 改动文件

| 文件 | 内容 |
| --- | --- |
| `crates/aineo-core/src/lib.rs` | 导出 setup 和 link 模块。 |
| `crates/aineo-core/src/setup.rs` | 通过 System 管理入口，按路径去重、判断归属和回滚。 |
| `crates/aineo-core/src/setup/windows.rs` | 实现用户 PATH、HKCU 协议键和快捷方式读写。 |
| `crates/aineo-core/src/setup/shortcut.ps1` | 用 WScript.Shell 在开始菜单创建临时快捷方式后替换。 |
| `crates/aineo-core/src/setup/tests.rs` | 用假 System 验证安装、免写、卸载和恢复。 |
| `crates/aineo-core/src/link.rs` | 限定两种动作，复用 is_valid_id，测试合法和异常输入。 |
| `crates/aineo-core/src/migrate/mod.rs` | 两种卸载成功后清理当前程序的入口。 |
| `crates/aineo-cli/src/main.rs` | 增加隐藏的 setup 命令并打印结果。 |
| `crates/aineo-cli/tests/install_script.rs` | 在临时目录测试安装、升级、占用、校验、回滚和目录联接。 |
| `apps/desktop/src-tauri/src/main.rs` | 启动时登记 aineo 链接，处理首次和单实例参数，衔接队列与事件。 |
| `apps/desktop/src/App.tsx` | 先订阅事件再取待处理链接，按本地登记跳转详情。 |
| `apps/desktop/src/Discover.tsx` | 复用安装确认框，已安装时提供打开详情按钮。 |
| `apps/desktop/src/i18n.ts` | 增加三种链接提示文案。 |
| `apps/desktop/src/model/link.ts` | 按链接、软件目录和登记状态决定界面行为。 |
| `apps/desktop/src/model/link.test.ts` | 覆盖确认、缺失、已安装、打开和坏链接。 |
| `install.ps1` | 校验发布包、检查进程和路径、暂存与替换两个程序，并在失败时恢复。 |
| `xtask/src/main.rs` | 注册 package 命令及帮助。 |
| `xtask/src/package.rs` | 构建前端及两个 release 程序，用 PowerShell 打包和校验，包含产物测试。 |
| `.github/workflows/release.yml` | 推送 v* 标签时在 Windows 构建并用 gh 创建 Release。 |
| `docs/install.md` | 说明一行安装、指定目录和来源、升级、卸载及信任风险。 |
| `README.md` | 增加安装入口和说明链接。 |
| `openspec/changes/one-line-install/report.md` | 记录此次交付和验证证据。 |

除指定报告外，源码和文档均在 tasks.md 范围内。没有加依赖、改版本、修改旧测试期望、提交、推送或发布。

## 关键决定与理由

- setup 和 teardown 都按当前 exe 的父目录判断归属。`AINEO_HOME` 只影响数据位置。原有还原流程失败时保留入口，方便继续还原。
- 脚本接受本地目录、zip 直链或 GitHub Release API 地址。只提取两个固定文件名，拒绝路径中的目录联接、符号链接和 PATH 分隔符。独占创建 .new 文件，保留旧程序备份直到 setup 成功。
- 写系统入口前读取旧 PATH、协议名称、标记、命令和快捷方式目标。最后替换快捷方式，失败时恢复先前的写入。桌面启动只检查协议，已指向本程序就跳过写入。
- 桌面前端订阅就绪前由后端暂存链接。open 仅查本地登记，install 等软件目录加载后才显示确认或提示。收到链接不会调用安装、更新或启动软件。
- release 构建启用 tauri/custom-protocol 以嵌入前端。Windows PowerShell 子进程使用自身默认模块路径，避免从 PowerShell 7 继承不兼容的模块路径。

## 测试

新增 core 8 条、安装脚本 6 条、xtask 1 条、前端 5 条。除清单外还检查了第二个程序被锁定、路径被联接和旧协议登记不完整时的恢复。以下摘录保留命令结果，省略本机绝对路径。

### 红

第一次准备脚本样本时出现 `Get-FileHash : The term 'Get-FileHash' is not recognized`。隔离模块路径后确认脚本缺失。Vitest 默认进程池遇到 `spawn EPERM`，改用线程池后确认目标模块缺失。下列命令退出码均为 1。

```text
cargo test -p aineo-core --lib -- setup:: link::
called `Result::unwrap()` on an `Err` value: "未实现"
test result: FAILED. 0 passed; 7 failed; 0 ignored; 0 measured; 165 filtered out

cargo test -q -p aineo-cli --test install_script
.../install.ps1' to the -File parameter does not exist.
test result: FAILED. 0 passed; 5 failed; 0 ignored; 0 measured; 0 filtered out

cargo test -p xtask package
test package::tests::打包产出压缩包和校验 ... FAILED
called `Result::unwrap()` on an `Err` value: "尚未打包"

pnpm test --pool=threads src/model/link.test.ts
Error: Cannot find module './link' imported from .../src/model/link.test.ts
Test Files  1 failed (1)

cargo test -p aineo-core --lib 保留不完整的协议登记
error[E0422]: cannot find struct, variant or union type `Protocol` in this scope

cargo test -p aineo-cli --test install_script 拒绝通过目录联接替换程序
test 拒绝通过目录联接替换程序 ... FAILED
  left: Some(0)
 right: Some(1)
```

### 绿

以下命令均退出 0。

```text
cargo test -p aineo-core --lib -- setup:: link::
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 165 filtered out

cargo test -p aineo-cli --test install_script
test 校验不符不动原安装 ... ok
test 重复运行只换程序 ... ok
test 正在运行时停下 ... ok
test 新装到指定目录 ... ok
test 拒绝通过目录联接替换程序 ... ok
test 第二个程序无法替换时保留旧版 ... ok
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

cargo test -p xtask package
test package::tests::打包产出压缩包和校验 ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 2 filtered out

pnpm --dir apps/desktop test --pool=threads
Test Files  9 passed (9)
Tests  32 passed (32)

cargo fmt --all
cargo fmt --all --check
git diff --check
cargo clippy --all-targets -- -D warnings
Finished `dev` profile [unoptimized + debuginfo] target(s) in 4.34s

cargo xtask package
✓ 2165 modules transformed.
Finished `release` profile [optimized] target(s) in 46.78s

cargo xtask package --skip-build --from target/x86_64-pc-windows-msvc/release
1b92f0c0fed738a5fb95611f20d83e28e99184706aaf7059d5733c077ad3d943  aineo-0.0.1-x86_64-windows.zip
```

对 work/dist 成品用临时 -Dir、-Source 和 -SkipSetup 安装，比较两个文件与 release 产物的 SHA256，再运行 version 和 --help。退出码 0，帮助中未显示 setup，临时目录已清理。

```text
aineo.exe SHA256 OK
aineo-desktop.exe SHA256 OK
aineo 0.0.1
```

## 风险与未验证项

- `cargo test` 和 `cargo test --no-fail-fast -q` 退出 1。已有的 CLI「后台启动和停止同步到列表和详情」、MCP「启动读日志再停止」、core「停止运行中的软件」均报 `taskkill exit code: 1 ERROR: Access denied`。请求在沙箱外重跑时审批工具返回 `Rejected("approval request failed")`，未提供进一步原因。未改动这些用例或停止逻辑。
- `cargo test -q --workspace -- --skip 后台启动和停止同步到列表和详情 --skip 启动读日志再停止 --skip 停止运行中的软件` 退出 0，合计 258 条通过。部分测试输出 SO_KEEPALIVE 警告。前端构建成功，有 518.07 kB 主包体积提示。`cargo xtask gate` 按分工留给主会话，没有生成门禁回执。
- 系统写入只用假 System 测试，PowerShell 脚本通过语法检查。没有改真实 PATH、注册表、开始菜单，未实机验证系统广播、托盘唤起、浏览器点击或真实 setup 与卸载。没有访问线上 Release 或触发 GitHub Actions。
- 回滚适用于脚本可捕获的失败。断电、进程被强制结束或回滚时文件又被锁定仍可能需要人工恢复，恢复失败会输出备份位置。

## 待确认术语 / 需要设计决策的问题

无。

### 审查修正（主会话）
- `install.ps1` 带 UTF-8 BOM：经 `irm | iex` 时 BOM 留在字符串首（pwsh 为 U+FEFF，5.1 为 `ï»¿`），报「'﻿param' is not recognized」。已去掉 BOM。
- 脚本测试改为按原始字节 UTF-8 解码后用脚本块执行，与 `irm | iex` 同路径；带 BOM 时 5/6 失败，去 BOM 后 6/6 通过。
- `exit 1` 改为 `throw`：经 `iex` 运行时 `exit` 会关掉用户的终端。
- 加 TLS 1.2（Windows PowerShell 5.1 访问 GitHub）；离线安装文档改用脚本块写法，避免 5.1 按 ANSI 读无 BOM 的中文脚本。
