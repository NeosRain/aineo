# tray-hub 交付报告

## 状态

完成实现。九个指定场景通过，完整 Rust 测试受沙箱进程权限限制，门禁和真机验收由主会话执行。没有新增依赖、修改版本、提交或推送。

## 改动文件

以下路径按目录分组。

### crates/aineo-core/src

- `lib.rs` 导出 tray 模块。
- `manifest.rs` 支持可选顶层布尔字段 tray，并检查托管标志与 API 环境变量的冲突。
- `install.rs` 新安装软件默认不声明托管。
- `registry.rs` 新登记软件默认不声明托管，复用已检查的 apps 目录。
- `launch.rs` 为托管软件启动的子进程注入标志，复用入口查找逻辑。
- `tray.rs` 按软件运行状态和清单生成各端共享的菜单模型。
- `tray/fold.rs` 实现路径匹配、收起状态、原值记录和恢复。
- `tray/icons.ps1` 按类型读取 Windows 11 图标偏好并输出 UTF-8 JSON。
- `tray/tests.rs` 覆盖菜单、真实子进程、假注册表及异常恢复。
- `prefs.rs` 保存两项偏好，同步 Run 值并在失败时恢复原设置。
- `toggle.rs` 扩展测试用假 Host，记录 Run 值并模拟拒绝访问。
- `migrate/mod.rs` 在两种卸载路径分流之前恢复所有托盘记录，复用软件文件夹锁。
- `migrate/tests.rs` 用临时桌面和假 Host 验证两种卸载模式。

### CLI 与 MCP

- `crates/aineo-cli/src/main.rs` 增加 `aineo tray` 和 `aineo tray fold <id> on|off`。
- `crates/aineo-cli/tests/cli.rs` 验证菜单 JSON 和灰显状态。
- `crates/aineo-mcp/src/lib.rs` 增加只读工具 `get_tray_menu`。
- `crates/aineo-cli/tests/mcp.rs` 验证工具数量、只读提示和实际调用。

### apps/desktop

- `src-tauri/src/main.rs` 注册托盘初始化、窗口事件和三个命令。
- `src-tauri/src/tray.rs` 创建单个托盘图标，处理菜单构建、执行、刷新和错误通知。
- `src-tauri/src/api.rs` 向详情页提供托管标志。
- `src-tauri/tauri.conf.json` 初始隐藏主窗口，普通启动再显示，避免 `--tray` 闪窗。
- `src/App.tsx` 接入两项托盘偏好、详情跳转、状态刷新和错误提示。
- `src/Detail.tsx` 为未适配软件提供收起开关与不可用原因。
- `src/i18n.ts` 补充托盘相关中文文案。

### 文档

- `docs/integration.md` 新增托盘托管、三种语言示例和溢出区说明。
- `docs/manifest.md` 按 AGENTS.md 的清单同步要求补充兼容性说明和注释示例，这是 tasks 范围外的唯一产品文件。
- `integrations/prompt.md` 提示先核实软件是否响应托管标志。
- `integrations/skills/aineo-integrate/SKILL.md` 同步托管声明与检查步骤。
- `openspec/changes/tray-hub/report.md` 保存交付记录。

## 关键决定与理由

- 旧清单省略 tray 时按 false 处理，序列化也省略 false。托管变量单独注入，不影响 API 凭据的日志保护。仅在声明托管时拒绝 API 变量重名。
- 用 PowerShell 的注册表类型接口枚举子键，避免解析本地化命令输出。写入和删除都经 Host 调用系统 reg.exe。先原子保存 tray.json，再写 IsPromoted。重复开启保留最早原值，原本缺失的值在恢复时删除。恢复前核对子键和程序路径，防止误改已复用的子键。读取或写入失败时保留记录。
- 菜单移入和点击后异步刷新，只应用最新一轮结果。单选子菜单按当前值只勾选第一个匹配项。未适配功能不绑定命令，执行时再次检查清单。操作失败时显示主窗口并用现有 toast 提示，不增加通知依赖或权限。
- proposal 第 5 项要求新增一个只读工具，因此原有 MCP 工具清单测试由 30 项同步到 31 项，原有工具及其权限断言全部保留。

## 测试

九个指定场景以外，还验证了 MCP 工具调用、重复开启、两种卸载模式、缺失的原值、子键复用、读取失败后重试、拒绝收起已适配软件、重复选项值和自启写入失败时的偏好恢复。

### 红

首次有效场景运行的输出节选。core 接口尚未定义时编译失败，退出码 101。

```text
cargo test --offline -p aineo-core --lib --message-format=short -- tray::tests 托盘偏好
crates\aineo-core\src\tray\tests.rs:11:40: error[E0425]: cannot find type `TrayApp` in this scope: not found in this scope
crates\aineo-core\src\tray\tests.rs:84:6: error[E0405]: cannot find trait `Host` in this scope: not found in this scope
crates\aineo-core\src\prefs.rs:217:9: error[E0425]: cannot find function `set_tray` in this scope: not found in this scope
error: could not compile `aineo-core` (lib test) due to 20 previous errors; 1 warning emitted
```

CLI 和 MCP 初次运行均退出 1，输出节选如下。

```text
cargo test --offline -p aineo-cli --test cli 打印托盘菜单
test 打印托盘菜单 ... FAILED
命令参数错误：error: unrecognized subcommand 'tray'

cargo test --offline -p aineo-cli --test mcp -- 列出全部工具 读取托盘菜单
test 读取托盘菜单 ... FAILED
test 列出全部工具 ... FAILED
{"jsonrpc":"2.0","id":2,"error":{"code":-32602,"message":"tool not found"}}
  left: 30
 right: 31
```

菜单实现后，其他接口尚未实现时的行为失败节选如下。

```text
test prefs::tests::托盘偏好 ... FAILED
test tray::tests::非Win11不支持收起 ... FAILED
test tray::tests::收进溢出区并可恢复 ... FAILED
test tray::tests::托管软件注入环境变量 ... FAILED
test result: FAILED. 4 passed; 4 failed; 0 ignored; 0 measured; 128 filtered out; finished in 0.04s
```

### 绿

以下定向命令均退出 0。

```text
cargo test --offline -p aineo-core --lib -- tray::tests 托盘偏好 自启写入被拒
test tray::tests::适配软件不允许收起 ... ok
test tray::tests::非Win11不支持收起 ... ok
test tray::tests::无功能且未运行不列出 ... ok
test prefs::tests::自启写入被拒时保留原偏好 ... ok
test prefs::tests::托盘偏好 ... ok
test tray::tests::适配软件菜单完整 ... ok
test tray::tests::开关与单选状态 ... ok
test tray::tests::未适配软件功能灰显 ... ok
test tray::tests::只还原仍匹配的图标并保留缺失值 ... ok
test tray::tests::托管软件注入环境变量 ... ok
test tray::tests::收进溢出区并可恢复 ... ok
test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 128 filtered out; finished in 0.10s

cargo test --offline -p aineo-cli --test cli --test mcp -- 打印托盘菜单 列出全部工具 读取托盘菜单
test 打印托盘菜单 ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 17 filtered out; finished in 0.06s
test 列出全部工具 ... ok
test 读取托盘菜单 ... ok
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 11 filtered out; finished in 0.05s
```

`cargo fmt --all`、`cargo fmt --all -- --check`、`cargo clippy --offline --all-targets -- -D warnings`、`git diff --check` 和 PowerShell 脚本语法检查均退出 0。桌面端 `pnpm exec vitest run --pool=threads` 通过 6 个文件共 22 个测试，`pnpm build` 退出 0。

## 风险与未验证项

- `cargo test --offline --no-fail-fast` 退出 1，共 207 通过、3 失败。下列三个原有测试都在停止测试子进程时收到 `taskkill exit code: 1 ERROR: Access denied`。没有更改其断言或停止逻辑。

```text
test 后台启动和停止同步到列表和详情 ... FAILED
test 启动读日志再停止 ... FAILED
test 停止运行中的软件 ... FAILED
error: 3 targets failed:
    `-p aineo-cli --test cli`
    `-p aineo-cli --test mcp`
    `-p aineo-core --test launch`
```

- 默认 `pnpm test` 因 `spawn EPERM` 无法创建子进程，改用线程池验证。沙箱外重跑前端和 Rust 测试的审批均返回 `approval request failed`。Vite 对主包 505.36 kB 给出体积提示。
- 使用假 Host 验证注册表行为，未写真实注册表。未在真实 Windows 桌面验证托盘菜单、关闭窗口、开机自启、Explorer 图标刷新或实际切换「双击隐藏」。鼠标移入后异步刷新，立即右键可能先看到上一轮菜单。
- 按分工未运行 `cargo xtask gate`，未截图。真机验收由主会话执行，实际切换需用户批准。

## 待确认术语 / 需要设计决策的问题

无。
