# api-connections：多个 API 连接（含自建），全局默认 + 每个软件单独指定，key 存 Windows 凭据管理器，启动时注入

用户已批准，直接开工。migrate 那单把系统调用都收进 Host trait、测试全用假实现，这单的凭据存取也照这个办法做。

## 背景（已核实/用户已定）
- 用户有多个 API，包括自己搭的中转。希望设一个全局默认，再给个别软件单独指定，比如软件 2 和 4 用某一个。
- 用户原话：「Key 不能明文保存……要保管得好一点」。所以 key 只存 Windows 凭据管理器，绝不写进任何文件、日志、MCP 返回值、错误信息。
- 用户选定的下发方式：
  - 从 aineo 启动的软件，把地址、key、模型注入成环境变量；
  - 不从 aineo 启动的，用 `aineo api get` 自己取。
  - 接入要做到「一句话」。

## 要做
1. **数据**：`<根目录>/connections.toml`（不含任何 key），用 toml_edit 读写，保留注释：
   ```toml
   default = "relay"
   [[connection]]
   id = "relay"; name = "我的中转"; kind = "openai"   # openai | anthropic | other
   base_url = "https://example.com/v1"; model = "deepseek-chat"   # model 可选
   [apps]
   tabletcam = "official"   # 某个连接 id，或 "none"=不使用；没写=跟随默认
   ```
2. **core `api` 模块**：
   - `list(home, secrets)` 返回每个连接的信息，带 `has_key: bool`，不带 key 本身。
   - 增删改：`add`、`update`、`remove`。删除连接时一并删掉它的 key，并清掉 `[apps]` 里指向它的条目。
   - 设置：`set_key`、`set_default`、`set_app(home, app, Choice::Default|None|Conn(id))`。
   - 取值：`resolve(home, secrets, app) -> Option<Resolved{conn, key}>` 和 `env_for(home, secrets, app) -> Vec<(String,String)>`。
   - 检测：`test(home, secrets, id)` 用 ureq 请求 `GET {base_url}/models`。kind 为 openai 时带 `Authorization: Bearer`，anthropic 时带 `x-api-key` 和 `anthropic-version: 2023-06-01`。返回「通 / HTTP 状态码 / 网络错误」，错误信息里不能出现 key。
   - 校验：id 用现有 id 规则；base_url 必须以 http:// 或 https:// 开头。
3. **凭据**：定义 `trait Secrets { get, set, delete }`。
   - 正式实现 `KeyringSecrets` 用 `keyring` crate（已加，`windows-native`），条目为 service=`aineo`、user=`connection:<id>`。
   - 测试一律用内存假实现，绝不碰真实的凭据管理器。
4. **清单 `[api]`**，表示这个软件要用 API：
   ```toml
   [api]
   kinds = ["openai"]          # 可选，限制可选的连接类型
   base_env = "OPENAI_BASE_URL" # 可选，默认 AINEO_API_BASE
   key_env = "OPENAI_API_KEY"   # 可选，默认 AINEO_API_KEY
   model_env = "OPENAI_MODEL"   # 可选，默认 AINEO_API_MODEL
   ```
   这样第三方写清单时，可以把变量名对上别人软件现成的环境变量，软件本身一行不改。
5. **启动注入**：`launch::launch` 对带 `[api]` 的软件调用 `env_for`，把结果设进子进程环境。没有连接，或连接没有 key 时，照常启动，不注入，也不报错。没有 `[api]` 的软件绝不注入。
6. **CLI** `aineo api`：
   - 子命令：`list`、`add <id> --name --kind --base-url [--model]`、`edit <id> …`、`rm <id>`、`default <id>`、`use <app> <id|default|none>`、`test <id>`。
   - `key <id>` 从标准输入读一行作为 key，不接受命令行参数，因为参数会出现在进程列表里。
   - `get <app> [--json]` 输出 base_url/model/key，这是给不从 aineo 启动的软件兜底用的，也是唯一会输出 key 的地方。
7. **MCP**：`list_connections`（不含 key）、`set_app_connection`、`set_default_connection`、`test_connection`。不提供设置 key、读取 key 的工具，key 不能经过 AI 的上下文。
8. **桌面**（新文件，尽量少改现有文件，因为另一单 ui-theme 正在重排布局）：
   - `src/ApiConnections.tsx`：设置页的「API 连接」分组。列出所有连接，有「默认」标记和「已存 key / 未设 key」；能添加和编辑（名称、类型、地址、模型、key 用密码框，留空表示不改）、删除、设为默认、检测。
   - `src/AppApi.tsx`：只在带 `[api]` 的软件详情里出现，一个下拉框，选项为「跟随默认（当前：xxx）/ 各连接 / 不使用」。
   - 对现有文件，只在 App.tsx 的设置页和 Detail.tsx 里各加一行挂载。Tauri 命令照上面的 core 函数一一对应。
9. **文档**：`docs/integration.md` 加「接入 API 连接」一节：
   - 开头一句话：「在 aineo.toml 加 `[api]`，软件读 `AINEO_API_BASE`/`AINEO_API_KEY`/`AINEO_API_MODEL` 即可」；
   - 再写变量改名的用法、`aineo api get --json` 兜底，以及从外部启动时取不到注入的情况。
   - `integrations/prompt.md` 和 `integrations/skills/aineo-integrate/SKILL.md` 同步加这一条。

## 不做
- 本地代理；按用量计费或统计；多个 key 轮换；托盘（第四批）。

## 场景清单
- 场景 1：添加连接后 list 能看到 has_key=false；set_key 后变成 true；connections.toml 全文不含 key 字符串 → `aineo_core::api::tests::添加连接与存key不落盘`
- 场景 2：默认是 A，软件 x 指定 B、软件 y 选「不使用」、软件 z 没写 → x 得到 B，y 得到无，z 得到 A → `aineo_core::api::tests::默认与单独指定`
- 场景 3：清单 `[api]` 配了 key_env="OPENAI_API_KEY" → env_for 用自定义变量名；没配就用 AINEO_API_* → `aineo_core::api::tests::环境变量名可自定义`
- 场景 4：删除连接 B → 它的 key 被删，指向 B 的软件改为跟随默认；删除默认连接 → 默认清空 → `aineo_core::api::tests::删除连接清理引用`
- 场景 5：kinds=["anthropic"] 的软件指定 openai 连接 → 报错 → `aineo_core::api::tests::类型不符被拒绝`
- 场景 6：检测：本地 tiny_http 返回 200 → 通；返回 401 → 报告 401，错误文本不含 key；Bearer 和 x-api-key 头按 kind 发送 → `aineo_core::api::tests::检测连接`
- 场景 7：没有 `[api]` 的软件 → env_for 为空；有 `[api]` 但连接没 key → 为空、不报错 → `aineo_core::api::tests::无声明或无key不注入`
- 场景 8：CLI `aineo api key relay` 从标准输入读 key；`aineo api get x --json` 输出 key；`aineo api list` 输出里不含 key → `tests/cli.rs::api命令key只经标准输入`（CLI 测试通过环境变量 `AINEO_SECRETS_FILE` 改用文件型假凭据，这个变量只在 debug/test 构建生效，release 里忽略。主会话核查：做不到就在 report.md 写明替代方案）
- 场景 9：MCP 的工具列表里没有任何能返回 key 的工具，list_connections 的结果不含 key → `tests/mcp.rs` 现有工具数断言更新 + `MCP列连接不含key`
- 场景 10：桌面下拉框的选项和「跟随默认（当前：xxx）」文字 → `src/model/api.test.ts`

## 决策
- key 只存 Windows 凭据管理器，MCP 不经手 key：用户要求 key 不能明文保存；AI 上下文会被记录，所以不让 key 进去。
- 下发方式为启动时注入环境变量加 `aineo api get` 兜底，不做本地代理：用户选定。代理要求 aineo 常驻，也更复杂。
- 「哪个软件用哪个连接」存在 connections.toml 的 `[apps]`，不写进软件清单：清单可能是第三方写的、可被覆盖，这个选择属于用户自己。

## 术语
| 术语 | 含义 | 代码里叫 | 别名/不要说 |
|---|---|---|---|
| API 连接 | 一个 API 服务的地址、类型、默认模型，key 另存凭据管理器 | `connection` | 接口、渠道 |
| 默认连接 | 软件没单独指定时用的连接 | `default` | |
| 凭据管理器 | Windows 自带的加密凭据存储，存 key 的唯一位置 | `Secrets` / `KeyringSecrets` | 钥匙串 |

## 依赖
- `keyring 3.6.3`（features `windows-native`）：读写 Windows 凭据管理器。主会话已加入 aineo-core。
