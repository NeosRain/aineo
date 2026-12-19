# desktop-settings：详情面板加「设置 / 操作」，aineo 自己的设置页

用户已批准，直接开工。上一单 app-settings 把设置项、开关、操作、备份都做进了 core，CLI 和 MCP 共用同一套返回结构——这单只把它接到界面上，不重写逻辑。

## 背景（已核实的事实）
- core 已有：`settings::describe/set/read_raw/write_raw`、`backup::list/restore`、`toggle::set`、`action::run`、`prefs` 读写（见 `openspec/changes/archive/*-app-settings/design.md` 与代码）。
- 桌面端：Tauri 命令在 `apps/desktop/src-tauri/src/main.rs`（调用 `api.rs`），右侧详情是 `src/Detail.tsx`，左侧导航「设置」页目前是占位，文案在 `src/i18n.ts`，Fluent UI v9，Win11 风格（设计稿 `docs/design/gui.md`）。
- 用户定：开关直接在 aineo 里拨，不用跳进软件；改设置前自动备份，可一键还原；需重启的项改完问「现在重启？」，能热生效的不问；没适配的软件照旧只能启动和管理，设置区不显示。

## 要做
1. Tauri 命令（薄包装 core，`spawn_blocking`）：`app_settings`、`set_setting`、`read_config`、`write_config`、`list_backups`、`restore_backup`、`set_toggle`、`run_action`、`get_prefs`、`set_prefs`。
2. 详情面板在基本信息下面依次加区块（没有内容的区块不显示）：
   - **开关**：每个开关一行，标签 + 说明 + Fluent `Switch`；`mixed` 状态显示为半选并提示「部分开启」；出错显示中文错误（含「需要管理员权限」）。
   - **设置**：按配置文件分组，每项按类型渲染 `Switch` / `Input` / `SpinButton` / `Dropdown`，带说明；改动即写入（文本/数字失焦或回车时写）；写入后若 `needs_restart` 弹确认「此项需要重启才生效，现在重启？」→ 是则 stop + launch。
   - **配置文件**：每个文件一行（路径、是否存在）+「编辑原文」按钮 → 对话框里等宽文本编辑，保存时调 `write_config`，格式错误把错误显示在对话框里不关闭；+「备份」按钮 → 列出备份（时间、大小），每份可「还原」（确认后）。
   - **操作**：每个操作一个按钮；执行中按钮转圈；完成后 toast 显示退出码，有输出时可展开查看。
3. 左侧导航「设置」页做成 aineo 偏好页：「配置备份份数」（`SpinButton`，1–100，默认 10）+ 显示根目录路径（可打开）。以后的 API 连接、托盘收纳、开机自启在此页追加，本单只留分组标题不放控件。
4. 纯逻辑抽到 `src/model/settings.ts` 并测试：值的显示/解析（bool/number/select/text）、开关状态到界面状态的映射、是否需要询问重启。
5. i18n 新增文案全部走 `src/i18n.ts`。

## 不做
- 迁移、分类、API 连接、托盘（后续批次）；不改 core 行为（发现 core bug 写进 report.md，不在本单改）。

## 场景清单
- 场景 1：软件有开关 → 详情里出现开关，拨动后状态随返回更新；返回 mixed → 显示部分开启 → `src/model/settings.test.ts`「开关状态映射」
- 场景 2：bool/number/select/text 各类设置项 → 正确显示当前值，输入非法数字不提交 → 「设置项值的显示与解析」
- 场景 3：改设置后返回 needs_restart=true → 询问重启；false → 不问 → 「是否询问重启」
- 场景 4：没有任何设置/开关/操作的软件 → 详情不出现这些区块 → 「无适配时不显示设置区」
- 场景 5：偏好页改备份份数 → 调 set_prefs，范围外的值被拦下 → 「备份份数校验」
- 场景 6：Rust 侧命令包装 → `aineo_desktop::api::tests::设置命令返回core结构`（临时根目录）

## 验收
- 场景测试全绿 + `cargo xtask gate`；主会话启动 GUI 截图，用平板摄像头和双击隐藏真机走查。
