# 在 Windows 上安装 aineo

适用于 Windows x64。首次发布后可从 GitHub 安装。请使用普通用户的 PowerShell，先[查看安装脚本](https://github.com/NeosRain/aineo/blob/main/install.ps1)，确认信任仓库、脚本和 Release 后再执行。

## 一行安装

```powershell
irm https://raw.githubusercontent.com/NeosRain/aineo/main/install.ps1 | iex
```

默认装到 `%LOCALAPPDATA%\Programs\aineo`。安装脚本下载最新 Release 的 Windows 压缩包和同名 `.zip.sha256` 文件，核对 SHA256 后解压，再运行 `aineo setup`。它会创建当前用户的开始菜单快捷方式，把程序所在目录加入用户 PATH，并登记 aineo 链接。打开开始菜单里的 **aineo**，或新开终端运行 `aineo version`。

根目录默认为两个 exe 所在的文件夹。`AINEO_HOME` 可以单独指定数据位置，开始菜单、PATH 和 aineo 链接始终指向程序所在目录。

## 指定目录或来源

要逐字检查将要执行的脚本，可以先把它读到变量中，查看后再执行最后一行。把示例路径换成你自己的专用文件夹。

```powershell
$script = irm https://raw.githubusercontent.com/NeosRain/aineo/main/install.ps1
$script
& ([scriptblock]::Create($script)) -Dir 'D:\Programs\aineo'
```

离线安装时，把脚本、一个 `aineo-<版本>-x86_64-windows.zip` 和配套的 `.zip.sha256` 下载到同一目录。确认脚本和文件来源后，在该目录运行以下命令。

```powershell
& ([scriptblock]::Create((Get-Content -Raw -Encoding UTF8 .\install.ps1))) -Dir 'D:\Programs\aineo' -Source .
```

`-Source` 也接受压缩包直链（在 URL 末尾追加 `.sha256` 获取校验文件）或 GitHub Release API 的地址。请只使用可信的 HTTPS 来源。

## 更新检查

桌面默认每天第一次打开时在后台检查 GitHub Release 来源的软件和 aineo 自己。检查只标记新版，不会自动安装。「我的软件」列表会显示「有更新」，点进详情可选择「更新到 …」。托盘顶部显示更新总数，点击可打开主窗口。

在「设置 → 关于」可以关闭自动检查，或点击「检查更新」立即刷新。命令行也可以操作。

| 命令 | 用途 |
| --- | --- |
| `aineo prefs --auto-update-check off` | 关闭桌面的每日检查，改为 `on` 可重新开启 |
| `aineo outdated` | 查看可更新项，同一本地日期复用缓存 |
| `aineo outdated --refresh --json` | 立即重新检查，以 JSON 输出结果 |

只读 MCP 工具 `check_updates` 接受可选参数 `refresh`。检查结果存入根目录下的 `cache/updates.json`。网络失败时保留相应项目上次查到的版本，在 `error` 中记录原因。恢复联网后可手动刷新。

## 升级

### 自我更新

在「设置 → 关于」看到新版时，点击「更新 aineo」。桌面会退出，完成后自动重新打开并显示结果。也可以运行 `aineo self-update`，命令立即返回，后台更新后不会自动打开桌面。请在 60 秒内退出同一程序目录的其他 aineo 命令、MCP 服务和托盘程序。助手不会强制结束进程。

自我更新使用随程序内置的 `install.ps1`，下载发布包和校验文件，核对 SHA256 后仅替换程序目录里的两个 exe。使用 `-SkipSetup` 跳过 PATH 和开始菜单设置。结果写到根目录下的 `cache/self-update.json`，桌面下次启动时读取并清除。校验失败时旧版保留。

### 手动升级

先从托盘退出 aineo，结束正在运行的 aineo 命令和 MCP 服务，再用原来的目录重跑安装命令。自定义目录要再次传入相同的 `-Dir`。

升级只替换 `aineo.exe` 和 `aineo-desktop.exe`。已有的 `apps/`、`settings.toml`、`connections.toml` 等数据留在原处。校验失败或程序仍在运行时不会替换文件。替换或设置入口失败时，脚本会尝试恢复旧版。如果出现恢复失败的提示，请保留提示中的备份文件。

## 卸载 aineo

在设置里选择卸载方式，或在终端二选一执行。

| 命令 | 结果 |
| --- | --- |
| `aineo teardown --keep` | 保留软件和配置，装回同一目录即可读取 |
| `aineo teardown --restore` | 尝试逐个放回已迁移的软件并恢复相关设置，在桌面写入还原说明 |

成功后，两种方式都会移除指向本副本的开始菜单快捷方式、用户 PATH 条目和 aineo 链接。退出 aineo 后手动删除两个 exe。若有还原失败的提示，请先保留整个根目录并查看桌面上的 `aineo 还原说明.md`。

## 信任和权限

- 一行命令会立即执行远程脚本。SHA256 能发现压缩包与校验文件不一致。两个文件来自同一来源，发布包尚未签名，无法靠这项校验判断发布者身份。
- 默认安装无需管理员权限。接管自启后，最高权限计划任务可能运行用户可写目录中的程序。能替换这些程序的人也可能让任务以最高权限运行其他代码。这与被接管软件原有的最高权限自启风险同级。请勿将根目录放在其他人可写的共享文件夹里。
- `aineo://install/<软件ID>` 只打开软件目录中的安装确认框。核对软件、仓库和位置后再确认。已安装时可以选择打开详情。`aineo://open/<软件ID>` 只查看已登记软件的详情。
