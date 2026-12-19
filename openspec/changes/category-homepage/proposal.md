# category-homepage：主分类 + 标签、GitHub/主页一键打开

用户已批准，直接开工。

## 背景（已核实的事实）
- 用户定：每个软件一个**主分类**（界面分组用）+ 任意标签（搜索筛选用）；分类名单用户可增删；清单里可写默认分类，用户在 aineo 里改了以用户的为准。软件详情能一键跳转 GitHub 地址。
- 现状：清单只有 `tags`，GUI 按标签分组（`apps/desktop/src/model/apps.ts`），没标签归「未分类」；详情「源码」按钮打开 `source_location`（GitHub 安装的是仓库地址，原地登记的是文件夹）。

## 要做
1. 清单新增 `category`（可选字符串）和 `homepage`（可选 URL，仅允许 http/https）。GitHub 安装时 `homepage` 自动填 `https://github.com/<owner>/<repo>`。
2. 偏好 `settings.toml` 新增 `categories`（有序列表），默认 `["AI", "硬件", "系统工具", "媒体", "开发", "其他"]`；core 提供增、删、改名、排序；删除或改名时同步改所有清单里用到它的软件（删除 → 清空该软件分类）。
3. core `registry::set_category(home, id, Option<String>)`、`set_tags(home, id, Vec<String>)`：只改清单这两个字段，其它内容和格式原样保留（用 toml_edit）。分类必须在名单里。
4. CLI：`aineo category <id> <分类|--clear>`、`aineo tag <id> --add x --remove y`、`aineo categories [--add x] [--remove x] [--rename a b]`；`list`/`info` 输出带 category、homepage。MCP：`set_category`、`set_tags`、`list_categories`。
5. 桌面：
   - 「我的软件」默认按主分类分组（名单顺序，未分类放最后）；视图切换旁加分组方式「按分类 / 按标签」。
   - 详情基本信息加「分类」下拉（名单 + 不分类）和标签编辑（输入回车添加、点 × 删除）。
   - 详情顶部按钮：有 `homepage` 时显示「主页」（是 github.com 的显示 GitHub 图标和文字「GitHub」），用系统浏览器打开（Tauri opener）。
   - 设置页加「分类」分组：列表增删改名、上下移动。
   - 搜索同时匹配名字、ID、描述、标签、分类。

## 不做
- 迁移（migrate 单）、在线目录。

## 场景清单
- 场景 1：清单写了 category/homepage → 解析与输出都带；homepage 非 http(s) → 报错 → `aineo_core::manifest::tests::分类与主页字段`
- 场景 2：设置分类只改这一字段，注释和其它段原样 → `aineo_core::registry::tests::改分类保留清单其余内容`
- 场景 3：分类不在名单 → 拒绝 → `aineo_core::registry::tests::分类必须在名单里`
- 场景 4：改名/删除分类 → 用到它的软件同步更新/清空 → `aineo_core::prefs::tests::分类改名删除同步到软件`
- 场景 5：没有偏好文件 → 默认 6 个分类 → `aineo_core::prefs::tests::默认分类名单`
- 场景 6：GitHub 安装 → homepage 自动填 → `aineo_core::install::tests::github安装自动填主页`
- 场景 7：桌面分组：按分类时名单顺序、未分类在最后；按标签时同旧逻辑；搜索命中分类和标签 → `src/model/apps.test.ts`
- 场景 8：主页按钮：github.com → 显示 GitHub；其它 → 显示「主页」；没有 → 不显示 → `src/model/apps.test.ts`
- 场景 9：CLI 改分类与标签端到端 → `tests/cli.rs::命令行改分类和标签`

## 术语
| 术语 | 含义 | 代码里叫 | 别名/不要说 |
|---|---|---|---|
| 主分类 | 每个软件唯一的分类，界面按它分组，名单可在设置里增删 | `category` | 类别 |
| 主页 | 软件的项目地址（多为 GitHub），详情里一键打开 | `homepage` | |
