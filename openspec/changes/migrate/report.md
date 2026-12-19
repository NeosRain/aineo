# migrate 交付报告

## 状态

部分完成。12 个需求场景已有自动化测试，核心、CLI、MCP、桌面和接入文档已接入。全工作区有三个进程停止测试因 taskkill 拒绝访问而失败。Windows 真机验收及门禁留给主会话。没有新增依赖、改版本、提交或推送。

## 改动文件

| 文件 | 改动 |
|---|---|
| `crates/aineo-core/src/lib.rs` | 导出迁移模块。 |
| `crates/aineo-core/src/manifest.rs` | 支持可选的 migrate、migrated_from 与 com，限制 DLL 路径。 |
| `crates/aineo-core/src/install.rs` | 安装生成的清单沿用旧默认值。 |
| `crates/aineo-core/src/registry.rs` | 复用目录复制并防止普通卸载丢失迁移记录。 |
| `crates/aineo-core/src/launch.rs` | 协调迁移锁并复用原入口的外部进程识别。 |
| `crates/aineo-core/src/toggle.rs` | 允许核心内部复用系统模块。 |
| `crates/aineo-core/src/toggle/system.rs` | 共享系统工具路径解析和执行逻辑。 |
| `crates/aineo-core/src/migrate/mod.rs` | 实现预演、迁移、确认删除、还原与批量卸载说明。 |
| `crates/aineo-core/src/migrate/files.rs` | 检查路径、复制校验、转换清单及验证记录。 |
| `crates/aineo-core/src/migrate/steps.rs` | 编排普通与管理员步骤及逆序回滚。 |
| `crates/aineo-core/src/migrate/system.rs` | 调用 Windows 工具，校验提权请求并读写结果。 |
| `crates/aineo-core/src/migrate/survey.ps1` | 查找卸载登记、快捷方式、计划任务和 Run 值。 |
| `crates/aineo-core/src/migrate/link.ps1` | 校验快捷方式所属位置和现有目标后改写。 |
| `crates/aineo-core/src/migrate/task.ps1` | 校验任务账户与动作，通过任务计划程序导入、删除任务。 |
| `crates/aineo-core/src/migrate/tests.rs` | 用临时目录和假 Host 覆盖 21 个迁移场景。 |
| `crates/aineo-cli/src/main.rs` | 增加迁移、还原、卸载和隐藏提权命令。 |
| `crates/aineo-cli/tests/cli.rs` | 验证预演打印位置和禁用原因且不改动文件。 |
| `crates/aineo-cli/tests/mcp.rs` | 按本单明确新增的三个工具将清单断言从 20 改为 23，检查只读提示。 |
| `crates/aineo-mcp/src/lib.rs` | 暴露预演、无需管理员权限的迁移与还原。 |
| `apps/desktop/src-tauri/src/main.rs` | 接入后台命令并在提权模式下直接处理请求。 |
| `apps/desktop/src/App.tsx` | 设置页增加卸载选项，操作后刷新详情。 |
| `apps/desktop/src/Detail.tsx` | 在位置行接入迁移与还原控件。 |
| `apps/desktop/src/Migration.tsx` | 显示计划、操作进度、删除确认和卸载确认。 |
| `apps/desktop/src/model/migrate.ts` | 定义计划类型及按钮状态。 |
| `apps/desktop/src/model/migrate.test.ts` | 验证可迁、禁用原因和还原三种状态。 |
| `apps/desktop/src/i18n.ts` | 补充迁移与卸载界面文字。 |
| `apps/desktop/src/style.css` | 调整位置行、长路径、进度和弹窗样式。 |
| `docs/integration.md` | 说明新字段、兼容性和使用方法，并更新平板摄像头示例。 |
| `openspec/changes/migrate/report.md` | 按交付要求记录改动和验证结果。 |

## 关键决定与理由

- 沿用登记时的路径检查和统一运行状态。用软件级文件锁隔离并发操作，确认删除前也检查原位置的进程。仅新增的已迁移状态要求先还原再普通卸载，以免丢失原任务 XML 和还原记录。
- 复制核对文件数、总大小和目录内容摘要。确认删除时若任一侧发生变化则停止；还原时若原件仍在且副本有未合并修改，或清单已被修改，也先停止，避免覆盖。保留原始 TOML 供精确还原。
- 沿用 toggle 中的任务计划程序 COM 和注册表类型化读取，避免解析本地化 CSV、命令输出和 XML 字符串。通过系统 XML DOM 改任务，保留原触发器和权限；用 reg.exe 写 Run 值。多个任务使用同名加序号，已有任务不覆盖。
- 提权请求绑定到根目录、软件、操作锁、步骤文件摘要和迁移记录，由固定操作生成步骤。迁移时一次请求处理该软件的管理员步骤；用户以后确认删除受保护目录时是独立操作。桌面使用自身的隐藏入口，不依赖旁边另有 CLI。MCP 不弹 UAC，不开放删除原件及卸载 aineo。
- 当前为便携版，没有找到 aineo 自身创建的安装登记。保留模式保留现有数据，提示退出后手动删除程序。批量还原逐个报告失败，说明文件保留历史。

## 测试

核心覆盖规格场景 1–10，另测并发、旧位置外部启动、同大小文件变化、绝对入口与配置、远程提权限制、记录篡改、部分失败、重复写说明及还原失败重试。CLI 和桌面覆盖场景 11、12。测试没有用真实软件执行迁移。

### 红

首次有效失败输出节选，已去除机器路径。Cargo 退出码 1。Vitest 默认进程池遇到 spawn EPERM，改用线程池后退出码 1。

```text
cargo test -p aineo-core --lib migrate::tests
error[E0425]: cannot find type `Home` in this scope
error[E0425]: cannot find function `run_with` in this scope
error: could not compile `aineo-core` (lib test) due to 55 previous errors; 1 warning emitted

cargo test -p aineo-cli --test cli 迁移预演不改动
test 迁移预演不改动 ... FAILED
命令参数错误：error: unrecognized subcommand 'migrate'

node node_modules/vitest/vitest.mjs run --pool=threads src/model/migrate.test.ts
FAIL  src/model/migrate.test.ts [ src/model/migrate.test.ts ]
Error: Cannot find module './migrate'

migrate::tests::迁移中禁止并发操作 --- FAILED
migrate::tests::删除前检查外部启动的原件 --- FAILED
migrate::tests::再次卸载保留上次还原说明 --- FAILED
```

首轮编译后核心 11 过 1 败。新测试中 Run 的期望值混用了正反斜杠，已按 Windows 路径逐段构造。

### 绿

以下专项命令退出码均为 0，输出节选如下。

```text
cargo test -p aineo-core --lib migrate::tests
test result: ok. 21 passed; 0 failed; 0 ignored; 0 measured; 81 filtered out; finished in 0.21s

cargo test -p aineo-cli --test cli 迁移预演不改动
test 迁移预演不改动 ... ok

cargo test -p aineo-cli --test mcp 列出全部工具
test 列出全部工具 ... ok

node node_modules/vitest/vitest.mjs run --pool=threads
Test Files  4 passed (4)
Tests  17 passed (17)

node node_modules/vite/bin/vite.js build
✓ 2153 modules transformed.
✓ built in 760ms

cargo clippy --all-targets -- -D warnings
Finished `dev` profile [unoptimized + debuginfo] target(s) in 2.74s
```

`cargo fmt --all`、`cargo fmt --all --check`、`git diff --check` 和 `node node_modules/typescript/bin/tsc --noEmit` 均退出 0。PowerShell AST 静态检查三个脚本均报告 0 个语法错误。

## 风险与未验证项

- `cargo test -q` 及 `cargo test --no-fail-fast -q` 退出 1。后者合计 160 过、3 败。三个原有进程测试均收到 `taskkill exit code: 1 ERROR: Access denied`。沙箱外运行的审批请求未成功，未放宽旧断言。失败用例为 CLI 的「后台启动和停止同步到列表和详情」、MCP 的「启动读日志再停止」、core 的「停止运行中的软件」。
- `cargo xtask gate` 按分工未运行。未在真机操作快捷方式、任务、Run 值、DLL、受保护目录或 UAC，未验收桌面实际交互。假 Host 验证步骤和回滚，不能证明真实任务 XML、系统权限和 COM 兼容性。
- 仅接管本用户的单程序交互登录任务。多动作、其他账户、不能安全重写的 Run 命令会报错。受保护旧目录已被删除时，复制回原处需要对父目录有写权限。提权白名单不含复制，普通权限不足时需本人以管理员身份执行还原。
- 迁移和确认删除是分开的用户操作，受保护目录删除可能单独弹 UAC。管理员步骤成功后若最终提交失败，逆向操作可能再请求授权。拒绝补偿、文件被占用、进程崩溃或突然断电时不能保证自动复原。递归删除也无法保证文件系统级原子性。
- 保留模式不自动删除正在运行的可执行文件。没有新增系统自卸载程序。真实目录必须是软件专用目录，操作对象是整个目录而非单个入口文件。

## 待确认术语

无。

## 需要设计决策的问题

若要求普通权限启动时也能一键还原已删除的 Program Files 原件，需要决定是否将限定到已验证迁移记录的回复制操作加入提权白名单。本次沿用规格给出的权限范围。
