# aineo

> AI 软件管理中枢 —— 一个地方装、管、启动你所有的 AI 小软件，人和 Agent 都能用。

**状态：早期开发中，还不能用。**

## 安装（Windows x64）

首次 Release 发布后，先[查看安装脚本](install.ps1)，确认信任来源后在 PowerShell 运行一行命令。

```powershell
irm https://raw.githubusercontent.com/NeosRain/aineo/main/install.ps1 | iex
```

默认装到 `%LOCALAPPDATA%\Programs\aineo`。从开始菜单打开 aineo，或新开终端运行 `aineo version`。升级前先从托盘退出，再运行同一命令。详见[指定目录、升级、卸载和权限风险](docs/install.md)。

## 想做成什么样

- 所有软件统一装在 aineo 的目录里，可以单独双击打开，也可以从 aineo 里启动
- 从在线目录一键安装别人推荐的 AI 软件（下载走作者的 GitHub Release，校验 sha256）
- 查看软件源码、套用别人分享的配置方案
- 自己写的软件放进来就自动出现（有 `aineo.toml` 清单即登记）
- 内置 MCP Server：让 Agent 帮你安装、启动、更新、登记软件

```powershell
aineo search 抠图
aineo install some-tool
aineo add github.com/someone/some-ai-tool
aineo run some-tool
aineo mcp            # 作为 MCP Server 运行
```

## 构建

需要 Rust（edition 2024）。

```
cargo build
cargo xtask gate     # 格式 + clippy + 测试
```

## 许可

MIT
