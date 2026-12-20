# one-line-install：一行安装、Release 打包与 aineo:// 链接

用户已批准，直接开工。catalog-discover 里断网回退缓存、失败整体回滚做得很稳，这单的安装脚本也要同样「要么装好，要么原样不动」。

## 背景（已核实/用户已定）
- 主仓库将发布为 `NeosRain/aineo`（用户稍后在 GitHub 建空仓库）；现在没有 `.github/`，也没有 Release。
- 根目录 = exe 所在文件夹（`AINEO_HOME` 可覆盖），软件在 `<根>/apps`，偏好 `settings.toml`、连接 `connections.toml` 等都在根目录。所以「升级」= 只换 `aineo.exe` 与 `aineo-desktop.exe`。
- 桌面端已有单实例插件（`apps/desktop/src-tauri/src/main.rs` 的 `tauri_plugin_single_instance::init(|app, args, _|…)`），第二次启动的参数会送到第一个实例；前端用 `listen("tray-detail")` 的 `showDetail(id)` 跳到详情。
- 「发现」页（`Discover.tsx`）已有安装确认框（`selected` 状态）；`catalog_list` 返回每个条目的 `status`。
- `migrate::teardown_with` 是卸载入口；快捷方式已有 `migrate/link.ps1`（WScript.Shell）的做法；`winreg` 已是依赖；软件 ID 校验用 `id::is_valid_id`。
- 默认装到 `%LOCALAPPDATA%\Programs\aineo`，可用参数指定。最高权限自启任务运行用户可写目录里的程序：与被接管软件原本的风险同级，写进文档，不改装 Program Files。

## 要做
1. **core `setup` 模块**（`setup.rs` + `setup/`）：`trait System`（读写用户 PATH、读写删 `HKCU\Software\Classes\aineo`、建删开始菜单 `aineo.lnk`），Windows 实现 + 测试用假实现。
   - 用户 PATH 写入经 PowerShell `[Environment]::SetEnvironmentVariable(...,'User')`（会广播，新终端立刻生效）；纯函数 `add_path(current, dir) -> Option<String>` / `remove_path`，比较忽略大小写和末尾 `\`。
   - 协议键：默认值 `URL:aineo`、空的 `URL Protocol`、`shell\open\command` = `"<aineo-desktop.exe>" "%1"`。`ensure_protocol(exe)`：已指向本 exe 不写。
   - `install(dir)` = 快捷方式（指向 `aineo-desktop.exe`）+ PATH + 协议；`uninstall(dir)` 三项全删，只删指向本目录的。
2. **core `link` 模块**：`parse(&str) -> Result<Link>`，`Link::Install(id)` / `Link::Open(id)`；只认 `aineo://install/<id>`、`aineo://open/<id>`（可带末尾 `/`），id 过 `is_valid_id`，其他一律报「无法识别的链接」。
3. **CLI**：隐藏命令 `aineo setup`（对 exe 所在目录执行 `setup::install`，打印结果）；`teardown` 两种模式都额外调用 `setup::uninstall`。
4. **桌面**：启动时 `ensure_protocol(current_exe)`，失败只记日志。首次启动参数和单实例回调参数里找 `aineo:` 开头的一项，解析后：首次启动存进待处理（命令 `take_pending_link`，前端挂载时取），已运行则唤起窗口并 emit `link`。前端纯函数 `model/link.ts` `decide(link, listing, registered)` 决定：跳「发现」并打开该软件确认框 / 显示已安装并给「打开」/ 提示「软件目录里没有这个软件」/ 跳详情 / 提示「未安装」/ 提示「无法识别的链接」。绝不自动安装。
5. **`install.ps1`**（仓库根）：`irm https://raw.githubusercontent.com/NeosRain/aineo/main/install.ps1 | iex`；参数 `-Dir`、`-Source`（本地文件夹或 URL，默认取 GitHub 最新 Release）、`-SkipSetup`（仅测试用）。流程：下载 zip 与 `.sha256` 到临时目录 → `Get-FileHash` 校验 → 若目标目录的 aineo 正在运行则提示「先从托盘退出 aineo 再运行」退出码 1 → 解压到临时目录 → 两个 exe 先复制成 `.new` 再改名覆盖 → 运行 `aineo setup` → 打印安装位置。任何失败清理临时文件，不动原安装。
6. **`cargo xtask package`**：构建前端与 release 版 cli、desktop，产出 `work/dist/aineo-<版本>-x86_64-windows.zip`（只含两个 exe）和同名 `.sha256`（`<hex>  <文件名>`）；`--skip-build --from <dir>` 供测试。xtask 只用标准库，打包和算哈希调 PowerShell。
7. **`.github/workflows/release.yml`**：推送 `v*` 标签时在 windows-latest 上跑 `cargo xtask package`，把 zip 和 sha256 传到该标签的 Release（`gh release create`）。
8. **文档**：`docs/install.md`（一行命令、指定目录、升级、卸载、风险说明），`README.md` 加安装段。

## 不做
- 镜像加速（M5）；Program Files 安装；签名；网页目录；`aineo://` 的其他动作。

## 场景清单
- 场景 1：新装，脚本装到指定目录，两个 exe 就位、打印位置 → `tests/install_script.rs::新装到指定目录`；setup 写入快捷方式、PATH、协议 → `aineo_core::setup::tests::安装写入入口`
- 场景 2：同上带 `-Dir` → 由场景 1 的测试覆盖（测试始终传 `-Dir`）
- 场景 3：已装再运行只换程序，`apps/`、`settings.toml` 原样 → `tests/install_script.rs::重复运行只换程序`；aineo 在运行时退出码 1、文件不变 → `tests/install_script.rs::正在运行时停下`（测试把 ping.exe 复制成 aineo-desktop.exe 运行，结束后杀掉自己启动的进程）
- 场景 4：sha256 不符时报错，原安装不变、无临时残留 → `tests/install_script.rs::校验不符不动原安装`
- 场景 5：PATH 已含该目录（大小写/末尾 `\` 不同）不重复添加 → `aineo_core::setup::tests::路径不重复添加`
- 场景 6：打包产出 zip（含且只含两个 exe）与正确的 sha256 行 → `xtask::package::tests::打包产出压缩包和校验`
- 场景 7–8：install 链接 → 解析为 Install；未装时决定「打开确认框」 → `aineo_core::link::tests::解析链接`、`src/model/link.test.ts`
- 场景 9：目录里没有 → 「软件目录里没有这个软件」 → `src/model/link.test.ts`
- 场景 10：已装 → 已安装 + 打开 → `src/model/link.test.ts`
- 场景 11：open 链接，已装跳详情、未装提示 → `src/model/link.test.ts`
- 场景 12：坏链接/未知动作/非法 id → 报错 → `aineo_core::link::tests::无法识别的链接`
- 场景 13：协议已指向自己不写，指向别处时改写 → `aineo_core::setup::tests::链接指向自己`
- 场景 14：卸载清理三项，只删指向本目录的 → `aineo_core::setup::tests::卸载清理入口`

## 决策
- 系统改动（PATH、协议、快捷方式）放在 Rust 的 `aineo setup` 里，脚本只管下载、校验、替换：Rust 部分可测、teardown 可复用。
- 链接只接受目录内 ID 且必须人工确认：防止网页诱导安装。
- 默认装到用户目录、不弹 UAC；最高权限自启的风险与被接管软件原本同级，写进文档。

## 术语
| 术语 | 含义 | 代码里叫 | 别名/不要说 |
|---|---|---|---|
| 一行安装 | 在 PowerShell 粘贴一行命令装好或升级 aineo | `install.ps1` | |
| aineo 链接 | 网页上 `aineo://install/<ID>`、`aineo://open/<ID>` 形式的链接，点了唤起 aineo | `link` | 协议链接、深链 |
