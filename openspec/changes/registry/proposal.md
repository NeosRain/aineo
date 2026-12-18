# registry：清单、总目录、扫描列出、登记、卸载

用户已批准，直接开工。这是 aineo 的第一单，地基打得好后面几单都顺——我们相信你的判断，按测试先行一步步来就好。

## 背景（已核实的事实）

- 仓库现在只有骨架：`aineo-core` 只有 `version()`，`aineo-cli` 只认 `aineo version`。
- 决策见 `docs/adr/0002-manifest-and-layout.md`：一个软件一个文件夹 `apps/<id>/`，里面有 `aineo.toml` 即登记；本体 `app/`、配置 `config/`、日志 `logs/` 分开放。
- 用户的软件有三类：exe（如 `HotkeyHint.exe`）、Python 脚本（`python admask.py`）、网页项目（`npm run dev`）。所以入口 = 程序 + 参数 + 工作目录，不只是 exe。

## 要做

### 核心库 `crates/aineo-core/src/`

- `home.rs`：`pub fn resolve_home(env_home: Option<&OsStr>, exe: &Path) -> PathBuf`——有 `AINEO_HOME` 用它，否则用 exe 所在文件夹（便携）。`pub struct Home { root }`，`apps_dir()` = `root/apps`。
- `id.rs`：`pub fn slugify(name: &str) -> String`：转小写，非字母数字的连续字符变一个 `-`，去首尾 `-`（`HotkeyHint`→`hotkeyhint`，`My Tool_v2`→`my-tool-v2`）。`pub fn is_valid_id`：小写字母、数字、连字符，1–64。
- `manifest.rs`：`Manifest`（serde + toml），格式：
  ```toml
  id = "hotkeyhint"
  name = "HotkeyHint"
  version = ""                 # 可空
  description = ""             # 可空
  [run]
  program = "HotkeyHint.exe"   # 相对 cwd 或 PATH 里的命令
  args = []
  cwd = "D:\\kaifa\\projects\\hotkey-hint\\dist"   # 绝对路径，或相对软件文件夹（如 "app"）
  [source]
  kind = "local"               # local = 原地登记；copy = 拷贝进 app/。install 单会加 github-release / git
  path = "D:\\kaifa\\projects\\hotkey-hint\\dist"  # 原地登记时的原文件夹
  ```
  `Source` 用 `#[serde(tag = "kind", rename_all = "kebab-case")]` 枚举，后续单子加变体。读清单时校验：id 合法且与文件夹名一致、`run.program` 非空。
- `registry.rs`：
  - `pub fn scan(home) -> Scan { apps: Vec<App>, errors: Vec<ScanError { folder, reason }> }`：遍历 `apps/` 下的文件夹；没有 `aineo.toml` 的忽略；清单坏的进 `errors`，不影响其他；按 id 排序。
  - `pub fn register(home, path, RegisterOptions { id, entry, copy }) -> Result<App>`：
    - id：给了 `--id` 用它，否则 `slugify(文件夹名)`；已存在则报错并提示 `--id`。
    - 入口：给了 `--entry "python admask.py"` 就用 `shell-words` 拆成 program + args；否则找该文件夹**顶层**的 `*.exe`，恰好一个就用它，零个或多个都报错并提示 `--entry`。
    - 原地（默认）：只建 `apps/<id>/aineo.toml`，`cwd` 与 `source.path` 写原文件夹的绝对路径；原文件夹一个字节都不动。
    - `copy`：整个文件夹复制到 `apps/<id>/app/`，`cwd = "app"`，`source.kind = "copy"`。
  - `pub fn uninstall(home, id, purge) -> Result<()>`：原地登记的删掉 `apps/<id>/` 整个（里面只有清单和日志），绝不碰原文件夹；`copy` 的删除 `app/` 和清单等，保留 `config/`；`purge` 时整个删。删完 `apps/<id>/` 若只剩空文件夹也删掉。
  - 所有删除前把目标路径规范化，确认在 `apps/<id>/` 之内（红线 4）。
- 错误类型用 `thiserror`，中文信息写清哪个软件、哪个路径。

### 命令行 `crates/aineo-cli`（clap derive）

`aineo list [--json]`、`aineo info <id> [--json]`、`aineo register <路径> [--id ID] [--entry "命令"] [--copy]`、`aineo uninstall <id> [--purge]`、`aineo version`。
- 总目录：`resolve_home(env::var_os("AINEO_HOME"), current_exe)`。
- `list` 人读格式：一行一个 `id  名字  版本  来源`；坏清单在后面另列 `! 文件夹：原因`。
- `--json`：`list` 输出 `{"apps":[{"id","name","version","source","cwd"}],"errors":[{"folder","reason"}]}`；`info` 输出单个对象（含完整 run 与 source）。
- 失败时 stderr 打中文错误，退出码 1；`info` 找不到软件时提示「没有这个软件：<id>」。

## 不做

启动（launch 单）、GitHub 安装与更新（github-install 单）、MCP、GUI、在线目录。不做递归找 exe。

## 场景清单

- 场景 1：没设 AINEO_HOME，算总目录，得到 exe 所在文件夹 → `home::tests::没设环境变量时总目录是exe所在文件夹`
- 场景 2：设了 AINEO_HOME，算总目录，用它 → `home::tests::设了环境变量时总目录用它`
- 场景 3：apps 下有合法清单，扫描，列出 id/名字/版本/来源 → `registry::tests::合法清单的软件被列出`
- 场景 4：某个清单格式坏或缺入口，扫描，其他照常列出、坏的报文件夹名和原因 → `registry::tests::清单写错的软件单独报错不影响其他`
- 场景 5：apps 下有没清单的文件夹，扫描，忽略它 → `registry::tests::没有清单的文件夹被忽略`
- 场景 6：执行 `aineo list --json` 和 `aineo info <id> --json`，输出可解析的 JSON → `crates/aineo-cli/tests/cli.rs::list和info支持json输出`
- 场景 7：登记只有一个 exe 的外部文件夹，apps/<id> 只有清单、入口指向原处、原文件夹不变 → `registry::tests::原地登记只写清单不动原文件夹`
- 场景 8：文件夹里有多个 exe 且没给入口，登记，拒绝并提示 --entry → `registry::tests::多个exe且没指定入口时不登记`
- 场景 9：带 --copy 登记，本体复制到 apps/<id>/app → `registry::tests::加copy时本体复制进app目录`
- 场景 10：没指定 ID，用文件夹名生成；重名拒绝并提示 --id → `id::tests::文件夹名转成软件id`、`registry::tests::id重名时拒绝登记`
- 场景 11：卸载原地登记的软件，只删 apps/<id>，原文件夹完好 → `registry::tests::卸载原地登记的软件不碰原文件夹`
- 场景 12：卸载拷贝登记的软件，保留 config；加 purge 全删 → `registry::tests::卸载拷贝登记的软件保留配置_加purge全删`
- 场景 13：给了 `--entry "python admask.py"`，登记，program=python、args=["admask.py"] → `registry::tests::指定入口命令被拆成程序和参数`

## 依赖

主会话已加进 Cargo.toml：`serde`（derive）、`toml`、`serde_json`、`thiserror`、`shell-words`（core）；`clap`（derive，cli）；`tempfile`（两者 dev-dependencies，测试临时目录）。

## 决策

- 入口是「程序 + 参数 + 工作目录」而不是单个 exe 路径：用户的软件有 exe、Python、npm 三类（Q3）。
- 默认原地登记、`--copy` 才拷贝：开发中的软件重新编译后 aineo 里直接是新版（Q2）。
- 总目录默认在 exe 旁边（便携），`AINEO_HOME` 可改（Q1）。
- 卸载默认保留 config，`--purge` 才全删（Q6）。

## 术语

| 术语 | 含义 | 代码里叫 | 别名/不要说 |
|---|---|---|---|
| 原地登记 | 软件留在原处，aineo 只放一份指向它的清单 | `Source::Local` | 软链接 |
| 拷贝登记 | 把软件复制进 `apps/<id>/app/` 再登记 | `Source::Copy` | |
| 入口 | 启动软件的程序 + 参数 + 工作目录 | `Run` | exe 路径 |
