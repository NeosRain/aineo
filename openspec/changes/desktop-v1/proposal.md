# desktop-v1：桌面界面第一版（我的软件 + 详情面板）

用户已批准，直接开工。M1 三单你做得很稳；这是用户第一次「看见」aineo，界面按样图来，细节上多花点心思。

## 背景（已核实的事实）

- 骨架已在 `apps/desktop`：Tauri 2 + React 19 + Vite + `@fluentui/react-components` v9 + `@fluentui/react-icons`；窗口透明 + Mica（`tauri.conf.json`）；文字集中在 `src/i18n.ts`；vitest 已配好。依赖都已装好，**不要加新依赖**（没有文件选择对话框插件，路径用输入框）。
- 设计：`docs/design/gui.md`——Win11 Fluent，**方案 A + B 结合**：主页 A 的卡片按标签分组（`docs/design/gui-option-a.png`），点卡片右侧滑出 B 的详情面板（`docs/design/gui-option-b.png`）。三张样图的 HTML 源在主目录 `work/mockup-gui/`（不在工作树里，看 png 即可）。
- 核心库：`registry::{scan, info, register, uninstall}`、`launch::{launch(Mode::Detached), try_status, stop}`、`install::{install, update}`、`logs::tail`、`home::resolve_home`；清单有 `tags`。Agent 动态（`activity`）由同时在做的 mcp-server 单加，本单先占位。

## 要做

### Rust（`apps/desktop/src-tauri/src/`）

- `api.rs`：可测试的纯函数，入参 `&Home`，出参可序列化的视图结构：
  - `list(home) -> ListView { apps: Vec<AppView>, errors }`，`AppView { id, name, version, description, tags, source /*local|copy|github-release|git*/, running }`
  - `detail(home, id) -> AppDetail { …AppView, dir, program, args, cwd, source_location: SourceLocation, logs: Vec<String> /*最近 200 行*/ }`；`SourceLocation::Url(https://github.com/<repo>)`（github-release / git）或 `Folder(路径)`（local 取原文件夹，copy 取 app 目录）
  - `launch / stop / register / install / update / uninstall` 包一层，错误转成中文 `String`
- `main.rs`：Tauri 命令薄封装 `api.rs`（耗时的 install / update 用 `tauri::async_runtime::spawn_blocking`）；根目录 `resolve_home(AINEO_HOME, current_exe)`，另给 `home_dir` 命令。

### 前端（`apps/desktop/src/`）

- `model/apps.ts`（纯函数，vitest 测）：`groupByTags`、`filterApps`、`sourceLabel`、`iconColor`、`loadViewMode / saveViewMode`。
- 布局：左侧导航（我的软件、发现、Agent 动态；设置固定在底部），选中项左侧蓝色竖条；内容区半透明白底、左上圆角，透出 Mica。
- **我的软件**：标题 + 数量；搜索框；视图切换（卡片 / 宫格 / 列表，记住选择）；「添加软件」主按钮。按标签分组，组标题带数量；一个软件有多个标签就出现在每个组；没标签的归「未分类」排最后。
  - 卡片（样图 A）：彩色圆角图标块（颜色由 id 决定，图标位显示名字首字）、名字、描述一行省略、来源与版本小标签、运行中绿点；右侧启动按钮（运行中变停止）。
  - 宫格：只有图标块 + 名字；列表：一行一个，含来源、版本、状态。
- **详情面板**（点卡片从右侧滑出，样图 B）：大图标、名字、描述、运行状态；按钮 启动/停止、文件夹、源码、更多（更新、卸载、彻底卸载，卸载要二次确认）；信息框（来源、位置、入口、标签）；运行日志框（等宽字体，最近 200 行，面板打开且软件在运行时每 2 秒刷新）；Agent 动态框占位「即将推出」。
- **添加软件**对话框：两个页签「本地文件夹」（路径、可选 ID、入口、是否拷贝）、「GitHub」（仓库、可选 ID、资产、入口、跳过校验）；提交时按钮转圈，成功关闭并刷新，失败在对话框内显示中文错误。
- 列表每 3 秒刷新运行状态。操作结果用 Toast 提示。
- 发现、Agent 动态：占位页（一句说明 + 图标）。设置：显示根目录和版本（只读）。
- 所有界面文字走 `i18n.ts`。

## 不做

快捷启动面板、在线目录、Agent 动态的真实数据、拖拽调整分类、深色模式、文件选择对话框、打包安装程序。

## 场景清单

前端（`src/model/apps.test.ts`）：
- 场景 1：软件按标签分组，未分类排最后 → `按标签分组且未分类在最后`
- 场景 2：一个软件有两个标签，出现在两个组 → `多标签软件出现在每个组`
- 场景 3：搜索不分大小写，匹配名字、ID、描述、标签 → `搜索匹配名字ID描述和标签`
- 场景 4：没存过视图模式时默认卡片，切换后再读取得到上次的选择 → `视图模式记住上次选择`
- 场景 5：同一个软件每次算出的图标颜色相同，不同软件尽量不同 → `图标颜色由id固定决定`
- 场景 6：来源显示为中文：本地、拷贝、GitHub、Git → `来源显示为中文标签`

后端（`src-tauri/src/api.rs` 的 tests，临时根目录）：
- 场景 7：列出软件，含标签和运行状态 → `api::tests::列出软件含标签和运行状态`
- 场景 8：看详情，含入口、位置和最近日志 → `api::tests::详情含入口位置和日志`
- 场景 9：GitHub 来源的「源码」是仓库网址，原地登记的是原文件夹 → `api::tests::源码位置按来源区分`
- 场景 10：操作不存在的软件，返回中文错误文本 → `api::tests::操作失败返回中文错误`

视觉验收由主会话运行界面截图，对照两张样图。

## 决策

- 布局按方案 A + B（用户 2026-12-18 选定，见 docs/design/gui.md）。
- 多标签软件出现在每个组：按用途找软件时不会漏。
- 图标先用「颜色块 + 首字」：多数 AI 软件没有像样的图标，自动取 exe 图标留到以后。
