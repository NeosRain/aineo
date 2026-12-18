# github-install：从 GitHub 安装、更新

用户已批准，直接开工。registry 那单的路径安全处理很到位（逐层查联接、失败只清理本次创建的目录），这单涉及下载和解压，同样的谨慎正好用得上。

## 背景（已核实的事实）

- registry 已合入：`Manifest { id, name, version, description, run, source }`，`Source` 现有 `Local { path }`、`Copy`（`#[serde(tag = "kind", rename_all = "kebab-case")]`）。`registry::uninstall` 对非原地软件默认保留 `config/`；目前「没有清单但文件夹还在」会占用 ID、拒绝覆盖。
- GitHub 的 Release 资产 JSON 有 `digest` 字段（形如 `"sha256:<hex>"`），老 Release 可能没有。
- 红线：下载必须校验、只写 aineo 自己的目录、路径规范化防逃逸、更新不覆盖 config。

## 要做

### `Source` 新增两个变体（`crates/aineo-core/src/manifest.rs`）

```toml
[source]
kind = "github-release"
repo = "owner/name"
tag = "v1.2.0"
asset = "tool-win-x64.zip"
sha256 = "..."          # 校验过的值；--no-verify 时为空
verified = true
```
```toml
[source]
kind = "git"
url = "https://github.com/owner/name"
rev = "<commit>"
```
安装后 `version` 写 Release 的 tag；git 来源写短 commit。

### `crates/aineo-core/src/install.rs`

- `pub fn install(home, spec: &str, InstallOptions { id, asset, entry, no_verify }) -> Result<App>`；`spec` 接受 `owner/name`、`github.com/owner/name`、`https://github.com/owner/name`。
- GitHub 地址可配置，测试指向本机假服务器：API 基址 `AINEO_GITHUB_API`（默认 `https://api.github.com`），clone 基址 `AINEO_GITHUB_WEB`（默认 `https://github.com`，测试可指向本地裸仓库所在目录）。有 `GITHUB_TOKEN` 就带 `Authorization: Bearer`。HTTP 用 `ureq`，走系统代理环境变量。
- 流程：查 `/repos/{o}/{r}/releases/latest`。
  - **有 Release**：选资产 →（下载到 `apps/.staging-<id>/`）→ 校验 → 解压或放置到 `app/` → 定入口 → 写清单 → 改名成 `apps/<id>/`。任何一步失败删掉 staging，什么都不留。
  - **404（无 Release）**：`git clone --depth 1` 到 staging 的 `app/`（调用系统 `git`），再定入口，其余同上。
- 选资产：可安装的是 `.zip` 和单个 `.exe`；名字含 `setup` / `installer` 的 `.exe` 和所有 `.msi` 视为安装程序。给了 `--asset` 就用它。否则：可安装的只有一个就选它；多个时只保留名字含 `windows` / `win` / `x64` / `x86_64`（不分大小写）的，剩一个就选，否则报错列出全部候选并提示 `--asset`。只有安装程序 → 报「这个软件只提供安装程序，aineo 暂不支持」。
- 校验：资产有 `digest` 就用 `sha2` 算下载内容比对，不一致 → 报错并删除半成品。没有 `digest`：没加 `--no-verify` 就拒绝并说明；加了就继续，清单 `verified = false`。
- 解压（`zip` crate）：先检查**所有**条目，有任何一条规范化后落在 `app/` 之外（`..`、绝对路径、盘符）就整单拒绝。压缩包顶层只有一个文件夹时把它摊平。单个 `.exe` 资产直接放进 `app/`。
- 定入口：`app/aineo.toml` 存在 → 取它的 `run`（以及 name/description），`cwd` 相对 `app`；否则给了 `--entry` 用它（`shell-words` 拆分，`cwd = "app"`）；否则 `app/` 顶层恰好一个 `.exe` 就用它；都不满足 → 报错提示 `--entry`，并删掉 staging。
- ID：给了 `--id` 用它，否则 `slugify(仓库名)`。
- **重装接上旧配置**：`apps/<id>/` 已存在、没有清单、且里面只有 `config/`（卸载时保留下来的）→ 允许安装，把新的 `app/` 和清单放进去，`config/` 不动。其他情况的同名文件夹照旧拒绝。
- `pub fn update(home, id) -> Result<UpdateOutcome { Updated { from, to } | UpToDate }>`：
  - `github-release`：查最新 Release，tag 与清单相同 → `UpToDate`；否则按同样规则选资产、校验，下载到 staging 准备好新 `app/` 后再替换（旧 `app/` 先改名、新的就位、再删旧的），`config/` 不动，清单更新 tag/asset/sha256/version。
  - `git`：在 `app/` 里 `git pull --ff-only`，commit 没变 → `UpToDate`，变了更新 `rev` 与 `version`。
  - `local` → 报「原地登记的软件不由 aineo 更新」；`copy` → 报「拷贝登记的软件不由 aineo 更新」。

### CLI

`aineo install <仓库> [--id ID] [--asset 文件名] [--entry "命令"] [--no-verify]`、`aineo update <id>`。输出说明装到了哪、用的哪个资产、是否已校验。

## 不做

在线目录（M4）、运行安装程序、自动配置 Python / Node 环境、私有仓库以外的鉴权方式、下载断点续传、批量 `update --all`。

## 场景清单

（测试用本机假服务器 `tiny_http` 模拟 GitHub API 与下载，用本地裸仓库模拟 clone；不连真实网络。集成测试放 `crates/aineo-core/tests/install.rs`。）

- 场景 17：最新 Release 只有一个 Windows zip，安装，下载、校验、解压到 app、登记 → `install::只有一个zip时下载校验解压并登记`
- 场景 18：下载内容与 sha256 不一致，安装，中止、不留半成品、不登记 → `install::校验不一致时中止且不留痕迹`
- 场景 19：Release 没有 sha256，不加 --no-verify 拒绝；加了就安装并记未校验 → `install::没有校验值时需要明确跳过`
- 场景 20：多个候选文件选不出唯一，安装，列出候选并提示 --asset；给了 --asset 就装它 → `install::多个候选时要求指定资产`
- 场景 21：只有 setup.exe 或 .msi，安装，提示只提供安装程序 → `install::只有安装程序时提示不支持`
- 场景 22：仓库没有 Release，安装，clone 到 app；既没自带清单也没 --entry 时提示补入口并删掉 clone、不登记 → `install::没有release时clone并要求入口`
- 场景 23：包里自带 aineo.toml 用它的入口；没有清单但只有一个 exe 用这个 exe → `install::按自带清单或唯一exe确定入口`
- 场景 24：压缩包里有路径逃出安装目录，安装，整单拒绝、什么都不留 → `install::压缩包路径逃逸时拒绝安装`
- 场景 25：Release 来源有新版，更新，换掉本体、config 原样；已是最新提示无需更新 → `install::release来源更新替换本体保留配置`
- 场景 26：git 来源，更新，git pull，config 不动 → `install::git来源更新拉取新提交`
- 场景 27：原地登记的软件，更新，提示原地登记的软件不由 aineo 更新 → `install::原地登记的软件不能更新`
- 场景 28：卸载安装来的软件，删本体留 config；加 --purge 全删 → `install::卸载安装来的软件保留配置`
- 场景 29：卸载后重装同一个软件，之前的 config 继续在 → `install::重装时接上保留的配置`

## 依赖

主会话已加：`ureq`（json）、`sha2`、`zip`、`hex`（core）；`tiny_http`（core dev-dependency）。

## 决策

- 只装免安装软件（zip / 单 exe），不运行安装程序：安装程序会写到 aineo 管不到的地方（Q8）。
- 没有 Release 就 clone（Q9）；没有校验值要 `--no-verify` 明确跳过（Q5）。
- 先在 `apps/.staging-<id>/` 准备好再改名就位：失败时一处删除即可，`list` 不会看到半成品（`.` 开头的文件夹不是合法 ID，扫描本就会忽略——实现时确认这一点）。
- 用系统 `git` 而不是 git2：省一个大依赖，用户机器上都有 git。
