# config-profiles 交付报告

## 状态

完成实现。工作树为 `ai/config-profiles`。未加依赖、改版本、提交或推送。按分工，门禁与合入交给主会话。

## 改动文件

| 文件 | 改动 |
|---|---|
| `crates/aineo-core/src/lib.rs` | 公开配置方案模块。 |
| `crates/aineo-core/src/profile.rs` | 定义方案和预览行，按清单导出、校验和匹配候选软件。 |
| `crates/aineo-core/src/profile/transaction.rs` | 按文件合并写入，管理备份、撤回记录、失败恢复与动态。 |
| `crates/aineo-core/src/profile/tests.rs` | 覆盖场景 1–8 及五个补充场景。 |
| `crates/aineo-core/src/settings.rs` | 抽出设置锁与持锁写入函数，供批量编辑复用。 |
| `crates/aineo-core/src/settings/document.rs` | 将已有文档编辑类型的可见性扩至核心库内部。 |
| `crates/aineo-core/src/manifest.rs` | 范围外小改动，为数字设置项增加可选上下限。 |
| `crates/aineo-core/src/backup.rs` | 范围外小改动，裁剪时保留上一次套用仍在引用的备份。 |
| `crates/aineo-core/src/activity.rs` | 增加套用、撤回的中文动态名。 |
| `crates/aineo-core/src/catalog.rs` | 生成兼容旧索引的推荐方案引用，限定下载路径并核验摘要。 |
| `crates/aineo-core/src/catalog/tests.rs` | 测试索引兼容、错误方案及本地 HTTP 下载校验。 |
| `crates/aineo-cli/src/main.rs` | 新增五个 profile 子命令和默认取消的确认流程。 |
| `crates/aineo-cli/tests/cli.rs` | 验证预览、取消、确认套用、撤回和导出。 |
| `crates/aineo-mcp/src/lib.rs` | 增加四个方案工具并复用客户端动态来源。 |
| `crates/aineo-cli/tests/mcp.rs` | 按规格第 4 项将工具总数由 32 调整为 36，验证读写提示与动态来源。 |
| `apps/desktop/src-tauri/src/main.rs` | 桥接核心库并只读取系统拖入事件提供的方案文件。 |
| `apps/desktop/src/App.tsx` | 监听拖入事件并在套用后定位软件。 |
| `apps/desktop/src/Detail.tsx` | 在软件详情中接入配置方案区。 |
| `apps/desktop/src/Profiles.tsx` | 提供勾选导出、文件选择、推荐列表、候选选择、对比确认和撤回。 |
| `apps/desktop/src/i18n.ts` | 补充方案界面文案。 |
| `apps/desktop/src/model/profile.ts` | 定义对比行状态样式和按钮文案。 |
| `apps/desktop/src/model/profile.test.ts` | 验证三种状态与按钮计数。 |
| `apps/desktop/src/model/activity.ts` | 显示套用与撤回的中文动态。 |
| `docs/catalog.md` | 说明方案收录、旧索引读取与 SHA256 校验。 |
| `docs/manifest.md` | 补充方案、上下限示例和命令用法。 |
| `docs/integration.md` | 补充可分享值的边界和 MCP 操作流程。 |
| `openspec/changes/config-profiles/report.md` | 记录决定、测试证据与未验证项。 |

## 关键决定与理由

- 清单实际使用独立的 `[[setting]]`。原结构没有上下限，新增可选 `min` 和 `max`，只对方案校验生效，旧清单无需迁移。
- 仅从声明的设置和纯设置开关取值。TOML 没有空值，未设置项及非标量不导出。不开启进程、自启或连接查询。合法设置与开关目标冲突时跳过冲突开关。无改动保留上一份撤回记录。
- 按解析后的文件路径分组，使用同一把设置锁和原子替换。写入前的原文既用于落盘备份，也保留在内存中供本次失败时反序恢复，包括撤回文件和原先不存在的配置文件。动态追加失败也触发恢复。
- 撤回先核对所有文件内容摘要和备份，再写回。文件在套用后又被编辑时拒绝覆盖。备份只留一份时，下一次套用可能在失败前挤掉前一次备份，因此保护当前撤回记录引用的副本，可能暂时多留一份。
- 目录只下载目标软件索引列出的相对路径。先校验原始字节摘要，再解析和核对软件 ID。桌面预览与套用使用同一份方案文本。保存文件使用 WebView 下载机制。

## 测试

规格 13 个场景覆盖导出、预览、合并备份、非法项、撤回、候选、失败恢复、目录校验及三个入口。另测动态失败、备份保留一份、撤回新建文件与后续编辑、设备连接方式与敏感设置、同路径多声明。

### 红

首次有效红测输出节选，去掉个人路径。核心库、CLI/MCP 和前端命令均退出 1。

```text
cargo test -q -p aineo-core profile::tests
error[E0425]: cannot find type `Profile` in this scope
error[E0425]: cannot find function `apply` in this scope
Some errors have detailed explanations: E0425, E0609.
error: could not compile `aineo-core` (lib test) due to 17 previous errors; 1 warning emitted

cargo test -q -p aineo-cli --test cli --test mcp --no-fail-fast 方案
命令行套用与撤回方案 --- FAILED
命令参数错误：error: unrecognized subcommand 'profile'
助手套用方案记来源 --- FAILED
{"jsonrpc":"2.0","id":3,"error":{"code":-32602,"message":"tool not found"}}

node node_modules/vitest/vitest.mjs run --pool=threads src/model/profile.test.ts
FAIL  src/model/profile.test.ts [ src/model/profile.test.ts ]
Error: Cannot find module './profile'
```

补充场景的失败输出节选，退出 1。

```text
profile::tests::后一次套用失败仍能撤回前一次 --- FAILED
test profile::tests::连接方式可分享但凭据和接口连接不可分享 ... FAILED
no entry found for key
test profile::tests::同一文件的不同声明也合并备份 ... FAILED
assertion `left == right` failed
  left: 2
 right: 1
```

### 绿

以下命令均退出 0，输出节选。

```text
cargo test -p aineo-core --lib profile::tests::
test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 175 filtered out; finished in 0.28s

cargo test -p aineo-core --lib catalog::tests::
test catalog::tests::索引收录方案 ... ok
test catalog::tests::方案校验不符拒绝 ... ok
test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 176 filtered out; finished in 0.24s

cargo test -p aineo-cli --test cli --test mcp --no-fail-fast -- 方案 列出全部工具
test 命令行套用与撤回方案 ... ok
test 列出全部工具 ... ok
test 助手套用方案记来源 ... ok

node node_modules/vitest/vitest.mjs run --pool=threads
Test Files  10 passed (10)
     Tests  33 passed (33)

node node_modules/typescript/bin/tsc --noEmit
node node_modules/vite/bin/vite.js build
✓ 2167 modules transformed.
✓ built in 1.22s
```

`cargo fmt --all`、`cargo fmt --all --check` 和 `cargo clippy --all-targets -- -D warnings` 均退出 0。Clippy 最后输出如下。

```text
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 20.80s
```

## 风险与未验证项

- `cargo test -q --no-fail-fast` 退出 1，共 275 项通过、3 项失败。失败均发生在既有 Windows 停止进程用例，未改动相关逻辑和断言。以下为输出节选。

```text
后台启动和停止同步到列表和详情 --- FAILED
启动读日志再停止 --- FAILED
停止运行中的软件 --- FAILED
taskkill exit code: 1 ERROR: Access denied
```

- 沙箱外重跑的审批请求返回 `Rejected("approval request failed")`。在沙箱内执行 `cargo test -q -- --skip 后台启动和停止同步到列表和详情 --skip 启动读日志再停止 --skip 停止运行中的软件` 退出 0，其余 275 项全部通过。安装测试有 SO_KEEPALIVE 提示，结果通过。按分工未运行 `cargo xtask gate`。
- 默认 Vitest 子进程启动报 `spawn EPERM`，改用线程池跑完全部前端测试。Vite 构建成功，提示主包 525.25 kB。未实机操作桌面文件下载、拖放与确认框，未访问线上目录。
- 沙箱拒绝额外 Python 手测向新建的临时目录写入，非递归清理该空目录也被拒绝。审批请求未通过，系统临时目录下可能残留空目录 `tmp49z9qpm3`。正式测试使用已有临时目录夹具。
- 方案不访问 aineo 凭据或 API 连接，额外排除了常见敏感键名。清单若将敏感内容伪装成普通文本设置，无法仅靠字段名辨认，分享前仍应检查。失败恢复覆盖函数返回的错误，未验证断电、进程强制退出或外部软件并发写入。

## 待确认术语 / 需要设计决策的问题

无。
