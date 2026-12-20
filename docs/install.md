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

## 升级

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
