# update-check：每日检查更新与 aineo 自我更新

用户已批准，直接开工。one-line-install 的安装脚本「先校验、再替换、失败还原」很扎实；自我更新直接复用它，不另写一套。

## 背景（已核实/用户已定）
- `install::update(home,id) -> UpdateOutcome{Updated{from,to}|UpToDate}`，`install::has_update(app)`（crate 内）判断 GitHub 来源的软件有无新 Release；`catalog::update_available` 目前只在「发现」页逐个调用。
- aineo 已在 `NeosRain/aineo` 发 Release（v0.1.0，资产 `aineo-<版本>-x86_64-windows.zip` + `.sha256`）。仓库根的 `install.ps1` 支持 `-Dir`、`-Source`、`-SkipSetup`，正在运行时会拒绝替换。
- 偏好在 `<根>/settings.toml`（`prefs::Prefs`）；缓存目录 `<根>/cache/`；托盘菜单模型在 `tray::menu`。
- 用户定：范围＝GitHub 来源软件 + aineo 自己；每天第一次打开时后台查一次；只标记、不自动更新；偏好可关；aineo 自我更新走「退出→后台脚本替换→重新打开」。

## 要做
1. **core `updates` 模块**：`check(home, force) -> Report{checked_at, apps:[{id, from, to}], aineo: Option<{current, latest}>, error: Option<String>}`，结果存 `<根>/cache/updates.json`。非 force 时同一本地日期已查过直接读缓存。网络失败：保留上次的 apps/aineo，只填 error，不报错。aineo 版本取 `releases/latest` 的 tag（去掉 `v`），按点分数字比较。GitHub API 地址可由测试注入（沿用 install 现有 tiny_http 测试的做法）。
2. **偏好** `auto_update_check`（默认 true），CLI `aineo prefs --auto-update-check on|off`，设置页开关。
3. **自我更新** `self_update::start(home, relaunch: bool)`：
   - `install.ps1` 用 `include_str!` 编进程序，不下载可执行脚本；
   - 写临时 helper 脚本并以分离进程启动 Windows PowerShell：等本目录的 `aineo-desktop.exe`、`aineo.exe` 退出（最多 60 秒）→ 运行内置 install.ps1 `-Dir <程序目录> -SkipSetup` → 把结果 `{ok, version|error, time}` 写 `<根>/cache/self-update.json` → `relaunch` 时重新打开 `aineo-desktop.exe`（成功或失败都打开）。
   - 桌面启动时读到 self-update.json 就提示「已更新到 x.y.z」或失败原因，然后删除它。
4. **CLI**：`aineo outdated [--refresh] [--json]`；`aineo self-update`（启动 helper 后立即退出，不重新打开界面，提示「将在后台更新」）。
5. **桌面**：启动时偏好开启则后台 `check(false)`；「我的软件」列表里可更新的软件显示小标记，详情页显示「更新到 x.y.z」按钮（调现有更新）；托盘菜单顶部「有 N 个更新」（点击打开主窗口）；设置页「关于」显示当前版本、「检查更新」按钮、有新版时「更新 aineo」（调 `start(relaunch=true)` 后退出应用）。
6. **MCP**：只读 `check_updates(refresh?)`。

## 不做
- 自动安装更新；镜像；增量更新；更新 git 来源软件以外的新逻辑。

## 场景清单
- 场景 1：有新 Release 的软件和 aineo 新版都列出，版本写死比较 → `aineo_core::updates::tests::列出可更新项`
- 场景 2：当天第二次非 force 检查不发请求（服务端计数），force 重新请求 → `aineo_core::updates::tests::每天只查一次`
- 场景 3：服务端挂掉时保留上次结果并带 error，不返回 Err → `aineo_core::updates::tests::断网保留上次结果`
- 场景 4：偏好 auto_update_check 可开关并持久化 → `aineo_core::prefs::tests::自动检查更新偏好`
- 场景 5：版本比较 0.1.0 < 0.1.10 < 0.2.0，`v` 前缀忽略 → `aineo_core::updates::tests::版本比较`
- 场景 6：helper 等目标进程退出后用本地 `-Source` 完成替换并写成功结果（测试用临时目录、本地压缩包，进程是测试自己起的） → `tests/self_update.rs::等待退出后替换`
- 场景 7：校验不符时旧程序不变，结果文件写失败原因 → `tests/self_update.rs::失败保留旧版并记原因`
- 场景 8：CLI `outdated --json` 输出可更新列表 → `tests/cli.rs::列出可更新软件`
- 场景 9：前端：列表标记、托盘文案「有 N 个更新」、更新结果提示文案 → `src/model/updates.test.ts`、`aineo_core::tray::tests::托盘显示更新数`

## 决策
- 自我更新脚本内置在程序里，不在更新时下载脚本：只执行随版本审过的代码，下载内容只有压缩包且要校验。
- 自我更新传 `-SkipSetup`：只换程序，不在已有安装上新加 PATH/开始菜单；链接由桌面启动时登记。
- 断网静默：更新检查失败不打扰用户，下次再查。

## 术语
| 术语 | 含义 | 代码里叫 | 别名/不要说 |
|---|---|---|---|
| 更新检查 | 每天一次后台查软件和 aineo 有无新版本，只标记不安装 | `updates::check` | |
| 自我更新 | aineo 退出后由后台脚本替换自身程序再重新打开 | `self_update` | 热更新 |
