# mcp-server：让 Agent 通过 MCP 管理软件

用户已批准，直接开工。M1 三单你都交付得很稳，尤其是 github-install 的回滚和路径检查；这单是 aineo 和别家拉开差距的地方，照那个水准来。

## 背景（已核实的事实）

- 核心库已有：`registry::{scan, info, register, uninstall}`、`launch::{launch, status, try_status, stop}`（MCP 只用 `Mode::Detached`）、`install::{install, update}`、`logs::tail(home, id, lines)`、`home::resolve_home`。清单有 `tags`。
- 空 crate `crates/aineo-mcp` 已建，依赖已加：`rmcp`（server、transport-io、macros）、`tokio`、`serde`、`serde_json`、`schemars`；CLI 已依赖 `aineo-mcp` 和 `tokio`。
- GUI 的「Agent 动态」页要看到 Agent 做过什么（docs/design/gui.md），所以 MCP 的每次操作都要留记录。

## 要做

### 核心库：动态记录 `crates/aineo-core/src/activity.rs`

- `pub struct Record { time: u64 /*unix 秒*/, actor: String, action: String, app: Option<String>, ok: bool, detail: String }`（serde）。
- `pub fn append(home, &Record) -> Result<()>`：追加一行 JSON 到 `<根目录>/activity.jsonl`。
- `pub fn recent(home, limit) -> Result<Vec<Record>>`：最新的在前；坏行跳过不报错；文件不存在返回空。

### MCP Server `crates/aineo-mcp/src/lib.rs`

- `pub async fn serve(home: Home) -> Result<…>`：stdio 传输。server info 名字 `aineo`，instructions 用中文一句话说明能做什么。
- 工具（名字用英文蛇形，描述用中文，参数用 schemars 生成 schema）：

| 工具 | 参数 | 行为 |
|---|---|---|
| `list_apps` | 无 | 所有软件：id、name、version、description、tags、source 种类、running；清单坏的放 errors |
| `get_app` | id | 完整清单 + running + 最近 20 行日志 |
| `launch_app` | id | 后台启动 |
| `stop_app` | id | 停止 |
| `read_logs` | id, lines（默认 100，上限 2000）| 日志末尾 |
| `register_app` | path, id?, entry?, copy? | 登记 |
| `install_app` | repo, id?, asset?, entry?, no_verify? | 从 GitHub 安装 |
| `update_app` | id | 更新 |
| `uninstall_app` | id, purge? | 卸载 |
| `recent_activity` | limit（默认 50）| 最近的动态记录 |

- 只读工具（list_apps、get_app、read_logs、recent_activity）标 `readOnlyHint`；`uninstall_app` 标 `destructiveHint`。
- 每个**写操作**（launch/stop/register/install/update/uninstall）不论成败都 `activity::append`：`actor = "mcp:<客户端名>"`（取 initialize 里的 clientInfo.name，没有就 `mcp`），`ok`、`detail` 写结果或中文错误。
- 失败时返回 MCP 工具错误（`isError: true`），内容是核心库的中文错误信息，不让 server 崩。核心库是同步的，用 `tokio::task::spawn_blocking` 调用。
- 结果内容用 JSON 文本（结构与 CLI 的 `--json` 一致）。

### CLI

`aineo mcp`：以 stdio 运行 MCP Server（根目录规则同其他命令）。stdout 只能输出协议内容，日志写 stderr。

## 不做

HTTP/SSE 传输、鉴权、MCP 资源（resources）和提示词（prompts）、撤销操作、GUI 里的动态页（desktop 单做）。

## 场景清单

（集成测试放 `crates/aineo-cli/tests/mcp.rs`：用 `env!("CARGO_BIN_EXE_aineo")` 起 `aineo mcp`，`AINEO_HOME` 指临时目录，按行收发 JSON-RPC：initialize → notifications/initialized → tools/list / tools/call。被启动的测试程序用 `aineo-test-app` 的思路自建或用 `cmd /C`；不连外网。）

- 场景 1：Agent 连上并列出工具，能看到上表 10 个工具及中文描述 → `mcp.rs::列出全部工具`
- 场景 2：登记过一个软件，调 list_apps，得到它的 id、名字、标签和未运行 → `mcp.rs::列出软件`
- 场景 3：Agent 调 register_app 登记一个文件夹，之后 list_apps 能看到它，动态里有一条 actor 为 mcp:<客户端名> 的成功记录 → `mcp.rs::登记软件并留下动态`
- 场景 4：Agent 启动一个软件、读日志、再停止，日志里有该程序的输出，状态先运行后停止 → `mcp.rs::启动读日志再停止`
- 场景 5：Agent 操作不存在的软件，得到 isError 的工具结果和中文错误，server 继续可用，动态里记一条失败 → `mcp.rs::操作失败返回工具错误且服务不中断`
- 场景 6：调 recent_activity，最新的记录排在最前 → `activity::tests::最近动态按时间倒序`
- 场景 7：动态文件里有坏行，读取，跳过坏行返回其余 → `activity::tests::动态文件有坏行时跳过`

## 决策

- 工具名用英文、描述用中文：Agent 按名字调用，英文名在各家客户端里最稳；描述给人和模型看。
- 写操作都留动态记录：用户把软件交给 Agent 管，必须能事后看到 Agent 做了什么（GUI「Agent 动态」页）。
- MCP 和 CLI、GUI 共用核心库，不另写一套逻辑。

## 术语

| 术语 | 含义 | 代码里叫 | 别名/不要说 |
|---|---|---|---|
| 动态 | 对软件的一次操作记录（谁、做了什么、成没成） | `activity::Record` | 日志（日志专指软件自己的输出） |
