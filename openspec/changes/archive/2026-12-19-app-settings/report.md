# app-settings 交付报告

**状态为完成。** 分支 `ai/app-settings`。规格列出的场景全部通过。未提交、未推送，未改依赖、版本、桌面源码、BUGS 或术语表。

## 改动文件

以下 core 路径相对 `crates/aineo-core/src/`。

| 文件 | 改动 |
|---|---|
| `lib.rs` | 暴露七个模块，测试时加载共用样例。 |
| `manifest.rs` | 增加四个可选段，校验 ID、引用、类型、选项与控制声明。 |
| `install.rs` | 新安装生成清单时初始化空声明。 |
| `registry.rs` | 登记生成清单时初始化空声明。 |
| `launch.rs` | 让操作复用入口和工作目录解析。 |
| `activity.rs` | 统一记录变更结果和调用方，避免记录配置内容或操作输出。 |
| `prefs.rs` | 读写 settings.toml，提供临时文件写入与改名。 |
| `backup.rs` | 独占创建备份，倒序列出、按份数清理并支持还原。 |
| `settings.rs` | 提供设置视图、原文读写、加锁备份和重启判断。 |
| `settings/document.rs` | 通过 serde_json、toml_edit、rust-ini 读写三种配置。 |
| `toggle.rs` | 定义 Host，组合各部分状态和开关执行顺序，提供假系统测试。 |
| `toggle/system.rs` | 用 sysinfo、Windows 系统工具和只读属性查询实现 Host。 |
| `action.rs` | 按清单执行一次操作，并行限长收集输出，超时结束直接进程。 |
| `scaffold.rs` | 按登记 ID 创建目录、带注释的清单和 AINEO.md。 |
| `guide.rs` | 嵌入接入规范，测试其中每份清单。 |
| `fixtures.rs` | 在临时目录创建测试软件及声明。 |

| 其他文件 | 改动 |
|---|---|
| `crates/aineo-cli/src/main.rs` | 接入十条命令，按声明转换命令行值。 |
| `crates/aineo-cli/tests/common/mod.rs` | 为端到端测试添加只控制布尔设置项的开关。 |
| `crates/aineo-cli/tests/cli.rs` | 验证新建、设置、开关、偏好、规范和备份还原。 |
| `crates/aineo-cli/tests/mcp.rs` | 验证工具清单、读写设置、开关、备份还原和动态。 |
| `crates/aineo-mcp/src/lib.rs` | 注册十个工具，沿用阻塞任务和 MCP 调用方标识。 |
| `docs/integration.md` | 给出一句话适配、字段表和两份可解析的完整清单。 |
| `docs/manifest.md` | 链接接入规范，按 release.rs 修正资产筛选说明。 |
| `integrations/prompt.md` | 提供可直接转交 AI 的适配提示词。 |
| `integrations/skills/aineo-integrate/SKILL.md` | 提供新建和已有软件的接入步骤与验证方法。 |
| `openspec/changes/app-settings/report.md` | 按派单要求记录交付和验证证据，是范围外唯一指定文件。 |

## 关键决定与理由

- 保持旧清单输出兼容，空段省略。沿用安装与登记的信任边界，不自动导入下载本体中的系统控制声明。四类声明共用唯一 ID，字符规则沿用软件 ID。
- 明确声明的外部配置支持绝对路径和指定变量。拒绝上级路径及链接跳转。按软件加锁，先校验，再备份和原子替换。备份使用 UTC 毫秒，重名时独占创建下一毫秒的文件。份数必须为正，避免写前备份被立即删光。还原只接受当前配置备份列表中的名称。
- 原有 INI 键只替换对应值，并用 rust-ini 重新核对目标节和键，保留其他行、注释和换行。新增键由 rust-ini 序列化。TOML 继承原值修饰，JSON 保持键顺序。
- 动态由 core 记录。开关内部写设置、还原内部写原文不重复记账。MCP 在阻塞任务中传递调用方。操作超时以 `timed_out=true` 返回已有输出，CLI 提示超时并失败退出，动态把超时或非零退出码记为失败。
- Windows 查询通过系统自带 PowerShell 读取任务计划程序 COM 和 HKCU 属性，避免解析本地化文本。名称经环境变量传递。执行使用 schtasks.exe、reg.exe、taskkill.exe。文档使用可替换的示例路径，不写个人目录。
- 规格明确新增十个 MCP 工具，原测试 `列出全部工具` 的数量期望从 10 改为 20，并扩展中文描述和只读标记检查。

## 测试

覆盖场景 1 至 10 及子场景。另测重复 ID、非布尔引用、越界路径、INI 同名键和自定义布尔值、混合状态、两路输出上限、后代继承管道、MCP 动态归属及 CLI 原文还原。所有新文件测试使用 tempfile 临时目录。

### 红

`cargo test --locked -p aineo-core --lib` 首次失败，退出码 1。输出节选如下。

```text
error[E0425]: cannot find function `describe` in module `crate::settings`
  --> crates\aineo-core\src\manifest.rs:82:27
error[E0425]: cannot find function `new_app` in this scope
  --> crates\aineo-core\src\scaffold.rs:22:9
error: could not compile `aineo-core` (lib test) due to 64 previous errors; 7 warnings emitted
```

`cargo test --locked -p aineo-cli --no-fail-fast -- 命令行改设置和新建软件 通过mcp查看设置并拨开关 列出全部工具` 退出码 1。

```text
test 命令行改设置和新建软件 ... FAILED
assertion failed: aineo(root, &["new", "刷题助手"]).status.success()
test 列出全部工具 ... FAILED
  left: 10
 right: 20
test 通过mcp查看设置并拨开关 ... FAILED
{"jsonrpc":"2.0","id":2,"error":{"code":-32602,"message":"tool not found"}}
```

追加场景首次失败，分别暴露整份 INI 重写、动态误报成功、管道阻塞超时返回。

```text
settings::tests::修改ini布尔值保留其他行和注释 --- FAILED
action::tests::操作超时被结束 --- FAILED
assertion failed: !crate::activity::recent(&h, 1).unwrap()[0].ok
test action::tests::子进程继承输出管道时仍按期返回 ... FAILED
assertion failed: elapsed.as_secs() < 3
```

### 绿

定向复测退出码 0，输出节选如下。

```text
test 命令行改设置和新建软件 ... ok
test 列出全部工具 ... ok
test 通过mcp查看设置并拨开关 ... ok
test settings::tests::修改ini布尔值保留其他行和注释 ... ok
test action::tests::两路输出分别截断且不会堵塞 ... ok
test action::tests::操作超时被结束 ... ok
test action::tests::子进程继承输出管道时仍按期返回 ... ok
```

最终工作区测试共 129 项通过，0 失败，3 项过滤，退出码 0。以下为命令和非空测试组输出。

```text
cargo test --locked -q --no-fail-fast -- --skip 停止运行中的软件 --skip 后台启动和停止同步到列表和详情 --skip 启动读日志再停止
test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 1 filtered out; finished in 0.66s
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 1 filtered out; finished in 0.20s
test result: ok. 75 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 6.01s
test result: ok. 20 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.28s
test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 1 filtered out; finished in 3.16s
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

`cargo fmt --all`、`cargo fmt --all -- --check`、`cargo clippy --locked --all-targets -q -- -D warnings`、`git diff --check` 均通过。技能校验在已安装 PyYAML 的 Python 环境运行，`quick_validate.py` 输出 `Skill is valid!`。

## 风险与未验证项

- 按要求未调用真实系统开关、计划任务、注册表或 taskkill，过滤了上面三条明确调用 taskkill 的旧测试。未运行无过滤的全量测试、`cargo xtask gate` 或双击隐藏真机冒烟，后两项由主会话执行。安装测试输出 SO_KEEPALIVE 警告，该组 20 项通过。
- 进程结束与自启变更分步执行，后续步骤报错时已完成步骤可能保留，可重新查询各部分状态。计划任务启动后进程可能尚未可见。Windows 本机权限与 PowerShell 可用性仍需冒烟。
- 操作超时只结束直接进程，后代可能继续运行。已有 INI 文件新增键可能由 rust-ini 重排并丢失注释，备份保留原文。配置按 UTF-8 处理。

## 待确认术语 / 需要设计决策的问题

无。
