# aineo

> AI 软件管理中枢：一个地方装、管、启动你所有的 AI 小软件，人和 Agent 都能用。

**状态：早期版本，目前只支持 Windows x64。** 已发布 v0.1.0。配置方案、更新检查、设置搜索、「打开界面」、接入体检已在主线，随下个版本发布。

## 能做什么

- **放进来就能管**：每个软件一个文件夹、一份 `aineo.toml` 清单，有清单就自动出现。已有的软件可以原地登记，不用搬家，也照样能单独双击运行。
- **直接改设置**：清单里声明了设置项、开关和操作，就能在 aineo 里改软件自己的配置文件，写入前自动备份。
- **安装和更新**：从软件目录或作者的 GitHub Release 安装，校验 SHA256。每天检查一次更新，只提醒，不自动装。
- **桌面界面和托盘**：启动、停止、改设置、看日志。适配过的软件可以共用一个托盘图标。
- **配置方案**：导出、预览、套用别人分享的配置，随时撤回。
- **API 连接**：key 存在 Windows 凭据管理器，从 aineo 启动软件时自动提供给它。
- **给 Agent 用**：内置 MCP Server，Agent 可以安装、启动、改设置，每次改动都有记录。

## 安装

先[查看安装脚本](install.ps1)，确认信任来源后在 PowerShell 运行：

```powershell
irm https://raw.githubusercontent.com/NeosRain/aineo/main/install.ps1 | iex
```

默认装到 `%LOCALAPPDATA%\Programs\aineo`。从开始菜单打开 aineo，或新开终端运行 `aineo version`。升级前先从托盘退出，再运行同一命令。详见[指定目录、升级、卸载和权限风险](docs/install.md)。

## 常用命令

```powershell
aineo catalog list                  # 看软件目录
aineo install BurntSushi/ripgrep    # 从 GitHub Release 安装
aineo register D:\tools\my-app      # 登记已有的软件
aineo new 刷题助手                   # 新建自己的软件
aineo list                          # 列出软件
aineo settings <ID>                 # 看设置项、开关和操作
aineo set <ID> <设置项> <值>         # 改设置，自动备份
aineo run <ID>                      # 启动
aineo check                         # 检查清单，指出哪里要改
aineo mcp                           # 作为 MCP Server 运行
```

完整列表见 `aineo --help`。

## 让 AI 适配软件

跟 AI 说：「请读 `aineo guide`，给这个软件写清单，列出可改的设置、开关和操作，运行 `aineo check <ID>`，改到没有『必须改』。」规范全文见[接入规范](docs/integration.md)，清单字段见[清单格式](docs/manifest.md)。

## 构建

需要 Rust。桌面界面还需要 pnpm，而且要先构建前端，Rust 部分才能编译。

```
cargo build -p aineo-cli           # 只构建命令行
pnpm --dir apps/desktop install    # 首次构建桌面界面前运行
cargo xtask gate                   # 构建前端，再跑格式、clippy 和全部测试
cargo xtask package                # 打包到 work/dist
```

更多文档见 [docs](docs/README.md)。

## 许可

MIT
