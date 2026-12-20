# api-connections 交付报告

## 状态

完成。规格中的 10 个场景均通过。工作区全量测试有 3 项既有测试被沙箱拒绝执行停止进程操作，门禁和真实 Windows 凭据管理器验收按分工留给主会话。未修改依赖、版本、BUGS 或归档，未提交、推送。

## 改动文件

- `crates/aineo-core/src/lib.rs` 导出 api 模块。
- `crates/aineo-core/src/api/mod.rs` 实现连接元数据、选择、校验、解析、注入变量、详情选项和检测。
- `crates/aineo-core/src/api/secrets.rs` 定义 Secrets、Windows 实现和仅调试构建可用的跨进程假实现。
- `crates/aineo-core/src/api/tests.rs` 用内存假凭据、临时目录和本地 HTTP 服务验证核心行为。
- `crates/aineo-core/src/manifest.rs` 支持可选 [api]，校验类型和变量名。
- `crates/aineo-core/src/install.rs` 新安装生成清单时默认不声明 API。
- `crates/aineo-core/src/registry.rs` 登记生成清单时默认不声明 API。
- `crates/aineo-core/src/launch.rs` 用已读清单设置子进程环境，保护后台输出。
- `crates/aineo-cli/src/main.rs` 注册 api 命令，防止参数错误回显误传的 key。
- `crates/aineo-cli/src/api.rs` 实现九个子命令，只有 get 输出凭据。
- `crates/aineo-cli/tests/cli.rs` 覆盖标准输入、列表、编辑、取值、禁用、删除和 Windows 前台子进程注入。
- `crates/aineo-cli/tests/mcp.rs` 按规格将工具白名单从 26 更新到 30，验证列表和日志不泄漏。
- `crates/aineo-mcp/src/lib.rs` 新增列表、指定软件连接、设置默认和检测四个工具。
- `apps/desktop/src-tauri/src/connections.rs` 在后台线程调用 core，提供设置和详情命令。
- `apps/desktop/src-tauri/src/main.rs` 注册 Tauri 命令。
- `apps/desktop/src/ApiConnections.tsx` 实现设置分组、密码框、增改删、设默认和检测。
- `apps/desktop/src/AppApi.tsx` 仅为声明 API 的软件展示连接选择。
- `apps/desktop/src/model/api.ts` 生成兼容选项和当前默认名称。
- `apps/desktop/src/model/api.test.ts` 覆盖选项顺序、类型过滤和无默认文案。
- `apps/desktop/src/i18n.ts` 补充中文文案。
- `apps/desktop/src/App.tsx` 将原有空分组替换为一行挂载，另加一行 import。
- `apps/desktop/src/Detail.tsx` 增加一行挂载和一行 import。
- `docs/integration.md` 补充接入、改名、外部启动和凭据保护说明。
- `integrations/prompt.md` 同步接入提示和 Agent 使用限制。
- `integrations/skills/aineo-integrate/SKILL.md` 同步接入步骤和凭据边界。
- `openspec/changes/api-connections/report.md` 记录本次交付与验证证据。

## 关键决定与理由

- 复用根目录规范化、链接检查和原子写入。toml_edit 保留注释及未知字段。连接 ID 沿用现有规则，另保留 `default` 和 `none` 以免与选择语义冲突。地址拒绝内嵌凭据、查询参数和片段，避免敏感信息进入清单、列表和检测地址。
- `[api]` 是授权范围。未声明时不注入，也不通过 get 交出 key。无可用连接时 get 的 JSON 输出为 `null`。显式选择不兼容类型时报错，默认不兼容时跳过注入。详情选项只读元数据。启动和 env_for 共用同一逻辑，直接使用已读清单，避免启动期间二次读取不同版本。
- 凭据使用 service `aineo`、user `connection:<id>`。只在 debug_assertions 构建且显式指定 `AINEO_SECRETS_FILE` 时使用测试根目录下的模拟文件，出错不回退。release 不编译该分支。非 Windows 不提供明文存储。
- 检测不跟随重定向，认证头标为敏感值，不输出响应体或底层错误。other 未规定认证协议，检测不发 key。HTTP 允许自建服务使用，远程服务建议用 HTTPS。
- 补测证实后台软件打印环境变量会经 latest.log 泄漏到 MCP。后台进程可以比启动方运行更久，因此仅在实际注入时关闭子进程输出采集，日志写明原因。其余后台启动保持原日志行为。前台输出仍由软件直接送往终端。
- 两个现有 TSX 文件各有一行必要的 import，除此之外仅修改挂载点。未改现有样式和布局。按本单范围只更新指定接入文档，未改 docs/manifest.md、日志、CURRENT 或术语表。

## 测试

核心 7 个指定场景，另测编辑保留注释和校验、详情元数据以及跳转和网络错误。CLI、MCP 和桌面覆盖场景 8–10，另测前台注入和后台输出泄漏。所有凭据均为测试构造值，未访问真实凭据管理器。

### 红

首次有效失败输出节选，以下各组退出码均为 1。Vitest 默认进程池遇到 spawn EPERM，改用线程池得到模块缺失的失败。

```text
cargo test -p aineo-core --lib api::tests
error[E0405]: cannot find trait `Secrets` in this scope
error[E0425]: cannot find type `Connection` in this scope
error: could not compile `aineo-core` (lib test) due to 47 previous errors; 1 warning emitted

cargo test -p aineo-cli --no-fail-fast --test cli --test mcp -- api命令 MCP列 列出全部工具
test api命令key只经标准输入 ... FAILED
命令参数错误：error: unrecognized subcommand 'api'
test 列出全部工具 ... FAILED
  left: 26
 right: 30
test MCP列连接不含key ... FAILED
{"jsonrpc":"2.0","id":2,"error":{"code":-32602,"message":"tool not found"}}

node node_modules/vitest/vitest.mjs run --pool=threads src/model/api.test.ts
 FAIL  src/model/api.test.ts [ src/model/api.test.ts ]
Error: Cannot find module './api' imported from …/src/model/api.test.ts

test 启动只向声明连接的软件注入 ... FAILED
  left: Some(0)
 right: Some(42)
test 注入后子进程误打印凭据不进入日志 ... FAILED
assertion failed: !logs.to_string().contains("fake-value")
error[E0425]: cannot find function `app_options` in this scope
```

### 绿

以下专项命令退出码均为 0，输出节选。

```text
cargo test -p aineo-core --lib api::tests
test api::tests::拒绝无效连接且编辑保留注释 ... ok
test api::tests::添加连接与存key不落盘 ... ok
test api::tests::类型不符被拒绝 ... ok
test api::tests::无声明或无key不注入 ... ok
test api::tests::删除连接清理引用 ... ok
test api::tests::检测连接 ... ok
test api::tests::环境变量名可自定义 ... ok
test api::tests::默认与单独指定 ... ok
test api::tests::下拉框仅需元数据且遵循清单 ... ok
test api::tests::检测不跟随跳转且不回显网络错误细节 ... ok
test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 116 filtered out; finished in 2.09s

cargo test -p aineo-cli --test cli --test mcp -- api命令 MCP列 列出全部工具 启动只向 注入后
test 启动只向声明连接的软件注入 ... ok
test api命令key只经标准输入 ... ok
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 14 filtered out; finished in 0.39s
test MCP列连接不含key ... ok
test 列出全部工具 ... ok
test 注入后子进程误打印凭据不进入日志 ... ok
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 9 filtered out; finished in 0.14s

node node_modules/vitest/vitest.mjs run --pool=threads
 Test Files  5 passed (5)
      Tests  20 passed (20)
node node_modules/vite/bin/vite.js build
✓ 2156 modules transformed.
✓ built in 683ms
```

- `cargo fmt --all`、`cargo fmt --all --check`、`cargo clippy --all-targets -- -D warnings`、`cargo check --release -p aineo-cli`、`git diff --check` 和桌面 `node node_modules/typescript/bin/tsc --noEmit` 全部退出 0。
- `cargo test --no-fail-fast -q` 退出 1。三项失败都包含 `taskkill exit code: 1 ERROR: Access denied`。沙箱外重跑申请返回 `Rejected("approval request failed")`，未获授权。未修改既有停止逻辑或放宽测试。
- `cargo test --no-fail-fast -q -- --skip 后台启动和停止同步到列表和详情 --skip 启动读日志再停止 --skip 停止运行中的软件` 最终退出 0，191 项通过，3 项过滤。

## 风险与未验证项

- `cargo xtask gate` 和真机凭据增删、假 key 检测由主会话运行，本次未运行。桌面已通过模型测试、类型检查、构建和 Rust 编译，未手动操作 GUI。
- 凭据与 TOML 无跨存储事务。删除先删凭据，随后写文件失败会留下无 key 的连接。桌面先保存元数据，存 key 失败会提示重新编辑。按规格，同一 Windows 用户的不同 aineo 根目录若使用相同连接 ID，将共用凭据条目。
- 仅向可信软件开放 [api]。软件收到环境变量后可自行写文件或输出，aineo 无法约束第三方程序自身行为。外部调用 get 时也须保护标准输出。

## 待确认术语 / 需要设计决策的问题

无。
