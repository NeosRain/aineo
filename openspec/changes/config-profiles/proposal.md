# config-profiles：配置方案的导出、套用、撤回与目录推荐

用户已批准，直接开工。one-line-install 的失败回滚和只认目录 ID 的链接做得很稳；方案套用同样要「要么全改，要么全不改」。

## 背景（已核实/用户已定）
- 术语表已有「配置方案」（`Profile`）。设置项由清单 `[[config]]` 下的 setting 声明，`settings::set(home,id,key,value)` 按设置项 ID 写，`settings::edit` 每次写文件都会经 `backup` 留一份备份；`backup::restore(home,id,config,name)` 可还原。
- 开关 `Toggle.controls` 由 `Setting` / `Process` / `Autostart` 组合。只含 `Setting` 的叫「配置型开关」。
- 软件目录 `catalog::Index { version, apps: Vec<Entry> }`，`Entry` 带 `manifest` 与 `manifest_sha256`；`catalog::fetch` 有缓存。
- 用户定：方案只装设置项的值和配置型开关状态，**API Key、API 连接永不入方案**；进程/自启开关不入方案；套用前对比、确认、备份，可撤回最近一次；目录收录方案；MCP 也能套用，但记动态并可撤回。

## 要做
1. **core `profile` 模块**。方案文件 `.aineo-profile`（TOML）：`version = 1`、`app`、`name`、`description`、`[settings]`（设置项 ID → 值）、`[toggles]`（配置型开关 ID → bool）。
   - `export(home, id, name, description, pick: Option<Vec<String>>) -> String`：默认全部设置项和配置型开关。
   - `preview(home, id, &Profile) -> Vec<Row>`：每行 `{key, label, current, wanted, status: change|same|skip(原因)}`。未知项、类型不对、select 不在选项里、数值越界都标 skip。
   - `apply(home, id, &Profile) -> Applied`：只写 change 行；**同一配置文件的多项合并成一次写入**（一次备份）；任何一步失败就用本次备份全部还原，再报错。成功后写 `<根>/apps/<id>/profile-undo.json`（方案名、时间、每个配置文件的备份名、开关原值），覆盖上一次的。记一条动态 `apply_profile`。
   - `undo(home, id)`：按 undo 文件还原，然后删除它；没有则报「没有可撤回的方案」。记动态 `undo_profile`。
   - `candidates(home, &Profile) -> Vec<String>`：本机找不到 `app` 时，列出至少声明了一个同名设置项的软件，按重合数降序。
2. **目录**：`catalog::build` 扫描 `apps/<id>/profiles/*.toml`，校验能解析、`app` 等于 `<id>`；`Entry` 新增 `profiles: Vec<ProfileRef{file, name, description, sha256}>`（`#[serde(default)]`，旧索引照常读）。`catalog::profile(home, id, file) -> Profile`：下载后 sha256 必须相符，否则拒绝。
3. **CLI**：`aineo profile export <id> [-o 文件] [--name] [--description]`、`aineo profile preview <id> <文件>`、`aineo profile apply <id> <文件> [--yes]`（无 `--yes` 时先打印对比再询问）、`aineo profile undo <id>`、`aineo profile list <id>`（目录推荐方案）。
4. **MCP**：`list_profiles(id)`、`preview_profile(id, profile_text | catalog_file)`、`apply_profile(...)`、`undo_profile(id)`。动态来源记客户端名。
5. **桌面**：详情页「导出方案」（勾选清单，默认全选，填名称说明，存文件）、「套用方案」（选文件或拖入窗口）、「推荐方案」列表（来自目录）、最近一次套用后显示「撤回」。对比表沿用现有确认框样式：change 行高亮，same 灰显，skip 写原因。拖入的方案不属于任何已装软件时按 `candidates` 让用户选。

## 不做
- 原样打包整个配置文件；方案的版本迁移；网页投稿界面。

## 场景清单
- 场景 1：导出默认含全部设置项和配置型开关，文件里没有任何连接/Key 字段 → `aineo_core::profile::tests::导出全部设置项`
- 场景 2：进程开关、自启开关不进方案 → `aineo_core::profile::tests::运行状态开关不导出`
- 场景 3：预览逐项给出当前值→方案值，相同项为 same → `aineo_core::profile::tests::预览对比`
- 场景 4：套用后值已改、同一配置文件只多一份备份、动态有 apply_profile → `aineo_core::profile::tests::套用并备份`
- 场景 5：未知项/类型不对/越界被跳过并写原因，其余照常改 → `aineo_core::profile::tests::跳过不合法的项`
- 场景 6：撤回后所有值回到套用前，再撤回报「没有可撤回的方案」 → `aineo_core::profile::tests::撤回最近一次`
- 场景 7：本机没有方案里的软件时，按重合设置项列出候选 → `aineo_core::profile::tests::候选软件`
- 场景 8：第二个配置文件写入失败时，第一个已改的文件还原 → `aineo_core::profile::tests::中途失败全部回滚`
- 场景 9：目录生成索引时带上方案及 sha256；app 与目录不符时报错；旧索引无 profiles 也能读 → `aineo_core::catalog::tests::索引收录方案`
- 场景 10：目录方案 sha256 不符时拒绝 → `aineo_core::catalog::tests::方案校验不符拒绝`
- 场景 11：CLI `profile apply --yes` 改值、`profile undo` 还原 → `tests/cli.rs::命令行套用与撤回方案`
- 场景 12：MCP `apply_profile` 记来源为客户端名 → `tests/mcp.rs::助手套用方案记来源`
- 场景 13：前端对比表行状态与按钮文案 → `src/model/profile.test.ts`

## 决策
- 方案只存设置项值，不打包配置文件：可读、可校验、不夹带路径和令牌。
- 按配置文件合并写入：一次套用每个文件只备份一次，撤回就是还原这些备份。
- MCP 可套用：改设置本就开放，套用可撤回且记动态。

## 术语
| 术语 | 含义 | 代码里叫 | 别名/不要说 |
|---|---|---|---|
| 配置型开关 | 只控制设置项的开关，可进配置方案 | `Control::Setting` 独占 | |
| 推荐方案 | 软件目录里收录的配置方案 | `ProfileRef` | 官方方案 |
| 撤回方案 | 把最近一次套用的方案改动全部还原 | `profile::undo` | 回滚 |
