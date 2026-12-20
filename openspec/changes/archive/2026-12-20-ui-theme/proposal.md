# ui-theme：桌面端改成「列表 + 常驻详情」布局，深浅色跟随系统（修 #006）

用户已批准，直接开工。上一单 migrate 的回滚设计和白名单提权做得很扎实，这单是纯界面，同样要求每个判断都能被测试锁住。

## 背景（已核实的事实）
- 用户电脑装了 Auto Dark Mode，夜间会把 Windows 切成深色。现在 `src/main.tsx` 把 FluentProvider 固定为 `webLightTheme`，`src/style.css` 里约 60 处颜色写死成浅色，窗口 Mica 却跟着系统变深，所以夜间文字和背景对不上（issue #006）。
- 浅色下也难看：系统把标题栏染成强调蓝色，卡片稀疏，层次弱。
- 用户选定的样图：`openspec/changes/ui-theme/mockup.png`（方案 B，左浅右深）。HTML 源在 `work/mockup-theme/b.html` + `base.css`，颜色令牌直接照抄 `base.css` 里的 `.light` / `.dark`。

## 要做
1. **颜色令牌**：在 `style.css` 顶部用 `:root[data-theme=light]` / `:root[data-theme=dark]` 定义 CSS 变量（取值照抄 `work/mockup-theme/base.css`），其余样式只引用变量，不再出现字面颜色（应用图标渐变、Fluent 组件除外）。
2. **主题跟随**：新增 `src/model/theme.ts`，导出纯函数 `resolveTheme(pref: "system"|"light"|"dark", systemDark: boolean): "light"|"dark"`。在 `main.tsx` 里用 `matchMedia("(prefers-color-scheme: dark)")` 监听系统变化，实时切换 `document.documentElement.dataset.theme` 和 FluentProvider 的 `webLightTheme` / `webDarkTheme`。同时调用 `getCurrentWindow().setTheme(...)`：跟随系统时传 `null`，否则传对应的值，让 Mica 也跟着变。
3. **主题偏好**：在 core `prefs` 的 `settings.toml` 里加 `theme = "system"|"light"|"dark"`，默认 `system`。新增 `prefs::set_theme`，非法值报错，保存时保留注释。Tauri 加 `set_theme` 命令，`get_prefs` 返回值带上 `theme`。设置页最上面加「外观」分组，放三个单选：跟随系统、浅色、深色。CLI 的 `aineo prefs` 也要显示和设置 theme（照现有 backup_keep 的写法）。
4. **自绘标题栏**：在 `tauri.conf.json` 里设 `"decorations": false`，窗口 label 明确写成 `main`。顶部画 36px 标题栏：logo、aineo 字样、最小化/最大化/关闭三个按钮，整条可拖动（`data-tauri-drag-region`），双击最大化。capabilities 里加上窗口相关的权限：`core:window:allow-minimize`、`allow-toggle-maximize`、`allow-close`、`allow-start-dragging`、`allow-set-theme`。
5. **「我的软件」改成方案 B**：
   - 页面分左右两栏。左栏约 260px：顶部搜索框，中间按主分类分组的紧凑列表（32px 图标、名称、一行状态：「本地 · 未运行」或绿点「运行中」），底部「添加软件」按钮。
   - 右栏常驻显示选中软件的详情卡片，内容就是现有 Detail 的全部分组：开关、设置项、操作、配置文件、位置与迁移、信息、日志。顶部一行放图标、名称，「分类 · 来源 · 状态」，启动/停止按钮，以及「⋯」菜单；更新、卸载、主页、GitHub 都收进这个菜单。
   - 打开页面时默认选中第一个软件，没有软件时显示现有的空状态。
   - 去掉卡片、网格、列表三种视图切换（`loadViewMode` 等相关代码一并删掉），也去掉右侧滑入动画和关闭按钮。
   - 窗口宽度小于 980px 时，左侧导航收成只显示图标（现有行为保留）。
6. 对话框（添加、配置原文、迁移、卸载 aineo）、toast、输入框、下拉框全部改用令牌，保证深色下可读。

## 不做
- API 连接、托盘（另两单）；发现页、Agent 动态的内容；改动 core 里 theme 以外的部分。

## 场景清单
- 场景 1：偏好「跟随系统」，系统深色 → 深色；系统浅色 → 浅色；偏好「深色」时不管系统都是深色 → `src/model/theme.test.ts`「解析主题」
- 场景 2：settings.toml 没有 theme → 返回 system；设为 dark 后重新读取得到 dark，原有注释还在；设为 "blue" → 报错且文件不变 → `aineo_core::prefs::tests::主题偏好默认跟随系统并可保存`、`aineo_core::prefs::tests::非法主题被拒绝`
- 场景 3：列表默认选中第一个软件；选中的软件被卸载后，改选第一个；列表为空时没有选中项 → `src/model/apps.test.ts`「默认选中与卸载后改选」（纯函数 `pickSelected(apps, current)`）
- 场景 4：左栏状态文字：未运行显示「来源 · 未运行」，自己启动的显示「运行中」，外部启动的显示「运行中（外部启动）」 → `src/model/apps.test.ts`「列表状态文字」
- 场景 5：CLI 执行 `aineo prefs --theme dark` 后，`aineo prefs` 能显示出 dark → `tests/cli.rs::设置主题偏好`

## 决策
- 用自绘标题栏，不用系统标题栏：系统标题栏会被用户的强调色染蓝，跟 Mica 和深色模式都不协调。代价是没有 Win11 的贴靠布局浮层，用户选的样图就是这样。
- 去掉三种视图切换：常驻详情布局下只需要紧凑列表。

## 术语
| 术语 | 含义 | 代码里叫 | 别名/不要说 |
|---|---|---|---|
| 主题 | 界面深浅色：跟随系统 / 浅色 / 深色 | `theme` | 夜间模式（用户口语，可接受） |
