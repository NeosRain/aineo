# catalog-discover：在线软件目录与「发现」页

用户已批准，直接开工。activity-page 的筛选分页做得很完整，「发现」页的搜索和分类可以沿用同样的思路。

## 背景（已核实/用户已定）
- 立项时就定了：在线目录放在独立仓库 `NeosRain/aineo-catalog`，投稿走 PR。用户已同意新建（2026-12-20）。
- 现有能力：`install::install(home, "owner/repo", InstallOptions{id, asset, entry, no_verify})` 从 GitHub 最新 Release 安装，下载的文件按 GitHub 提供的 sha256 校验；没有 Release 时走 git clone。`install::update` 负责更新。
- 「发现」页（App.tsx 的 discover）现在只显示「即将推出」。

## 要做
1. **目录格式**（写进 `docs/catalog.md`）：
   - 目录仓库的结构是 `apps/<id>/aineo.toml` 加生成出来的 `index.json`。
   - 每个 `aineo.toml` 是普通清单，source 必须是 `github-release`，其中 repo 必填，tag、sha256 留空，安装时取最新。清单里可以带上 setting、toggle、action、config、api、tray、category、tags、homepage 这些接入声明。
   - `index.json` 的格式为 `{ "version": 1, "apps": [ { id, name, description, category, tags, homepage, repo, asset?, entry?, manifest: "apps/<id>/aineo.toml", manifest_sha256 } ] }`。
2. **core `catalog` 模块**：
   - `build(dir) -> Index`：扫描 `apps/*/aineo.toml`，校验之后生成 index，按 id 排序。校验项：清单能解析、id 与文件夹名一致、source 为 github-release、repo 格式正确。
   - `check(dir)`：只校验，不写文件。
   - `fetch(home, force) -> Index`：从偏好 `catalog_url` 下载 index。默认 URL 是 `https://raw.githubusercontent.com/NeosRain/aineo-catalog/main/`，加上 `index.json`。下载结果缓存到 `<根目录>/cache/catalog.json`，6 小时内直接读缓存，`force` 时重新下载。网络失败时，有缓存就返回缓存并标记 `stale`，没有缓存才报错。
   - `install(home, id)`：
     - 从 index 找到条目，下载对应清单，sha256 必须等于 `manifest_sha256`，否则拒绝；
     - 调用现有 `install::install`（repo、asset、entry 取自条目）；
     - 成功后，把目录清单里的接入声明（setting、toggle、action、config、api、tray、category、tags、description、homepage）合并进安装生成的清单，run 和 source 以安装结果为准，`catalog = "<id>"` 记下来源；
     - 任何一步失败，都回滚到没装的状态。
   - `list(home)`：返回 index 每个条目，附带本机状态（未安装 / 已安装 / 可更新）。「可更新」沿用 install 现有的判断方式；查询失败时显示「已安装」，不阻塞页面。
3. **CLI**：
   - `aineo catalog build <dir>`：写 index.json。`aineo catalog check <dir>`：只校验。
   - `aineo catalog list [--refresh] [--json]`，`aineo catalog install <id>`。
4. **MCP**：只加 `search_catalog(query?, category?)`，只读。安装仍走现有的 `install_app`，不新增目录安装工具。
5. **桌面「发现」页**：
   - 顶部是搜索框和分类标签（全部 + 主分类）；内容是卡片网格，卡片上有图标首字、名称、简介、分类、GitHub 仓库名、状态按钮（安装 / 已安装 / 更新）。
   - 点「安装」弹出确认框，写明将从哪个 GitHub 仓库下载最新 Release、会按 sha256 校验、装到哪个目录。确认后才安装，期间显示进度，完成后提示并跳到「我的软件」选中它。
   - 顶部右侧有「刷新目录」，缓存过期时显示「目录可能不是最新」。
   - 目录下载失败且没有缓存时，显示空状态和错误原因，加一个「重试」。
6. **偏好**：`catalog_url`，设置页「软件目录」分组里可以改，必须是 https:// 开头。

## 不做
- 投稿界面（投稿走 GitHub PR）；评分、评论、截图；目录仓库本身的 CI（主会话另外建）。

## 场景清单
- 场景 1：build：两个合法清单生成按 id 排序的 index，manifest_sha256 正确（期望值写死）；id 与文件夹不一致、source 不是 github-release 时报错 → `aineo_core::catalog::tests::生成目录索引`
- 场景 2：fetch：本地 tiny_http 提供 index；6 小时内第二次 fetch 不发请求（服务端计数）；force 时重新请求；服务端挂掉时返回缓存并标 stale；没有缓存时报错 → `aineo_core::catalog::tests::下载与缓存`
- 场景 3：install：清单 sha256 不符时拒绝，且 apps 目录里没有残留 → `aineo_core::catalog::tests::清单校验不符拒绝安装`
- 场景 4：install 成功后，清单里有目录声明的 setting 和 toggle，`catalog` 字段为 id，run 来自安装结果（用本地 tiny_http 模拟 GitHub API 和 Release，沿用 install 现有测试的方法）→ `aineo_core::catalog::tests::安装合并接入声明`
- 场景 5：list 标出未安装 / 已安装 → `aineo_core::catalog::tests::本机状态`
- 场景 6：偏好 catalog_url 不是 https 时被拒绝 → `aineo_core::prefs::tests::目录地址必须https`
- 场景 7：CLI `aineo catalog check` 遇到坏清单时退出码非 0 并指出文件 → `tests/cli.rs::目录校验`
- 场景 8：桌面纯逻辑：按搜索词和分类过滤卡片，状态按钮文字 → `src/model/catalog.test.ts`

## 决策
- 目录只存清单，不存二进制，安装时取上游最新 Release 并按 GitHub 的 sha256 校验；清单本身靠 index 里的 manifest_sha256 防篡改。理由：目录仓库保持轻量，二进制的可信来源始终是上游。
- 安装必须由人在确认框里点；MCP 只能搜索，安装走已有的 `install_app`，不新增入口。

## 术语
| 术语 | 含义 | 代码里叫 | 别名/不要说 |
|---|---|---|---|
| 软件目录 | 在线的可安装软件清单集合（aineo-catalog 仓库） | `catalog` | 商店、市场 |
| 目录索引 | 目录仓库根目录的 index.json，列出所有条目和清单的 sha256 | `Index` | |
