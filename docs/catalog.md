# 软件目录

在「发现」页按名称、软件 ID、简介、标签、主分类或 GitHub 仓库搜索。点「安装」后，核对确认框里的仓库和目标文件夹，再点「确认安装」。安装成功后会在「我的软件」选中它，不会自动启动。

## 浏览与安装

```text
aineo catalog list
aineo catalog list --refresh --json
aineo catalog install tool
aineo update tool
```

`list` 返回目录条目和本机状态。JSON 输出的 `apps[].status` 有 `available`（未安装）、`installed`（已安装）、`updatable`（可更新）三种值。按软件 ID 匹配本机清单，按本机 Release 标签与上游最新标签是否相同判断更新。查询失败时保留「已安装」。本机清单的扫描错误列在 `errors` 中。

MCP 的 `search_catalog(query?, category?)` 只搜索，两个条件同时生效，返回 `apps` 和 `stale`。Agent 仍通过已有的 `install_app` 按仓库安装。需要合并目录接入声明时，请用「发现」页或 `aineo catalog install <id>`。

## 目录地址和缓存

「设置 → 软件目录」对应根目录 `settings.toml` 的顶层偏好。默认值如下。

```toml
catalog_url = "https://raw.githubusercontent.com/NeosRain/aineo-catalog/main/"
```

只填可信的 HTTPS 根地址，省略 `index.json`，不带凭据、查询参数或片段。客户端在此地址下读取索引和清单。索引里的摘要可以发现清单内容与索引不一致，无法替代对目录维护者的信任。

索引缓存在 `<根目录>/cache/catalog.json`，按目录地址区分，六小时内复用。「刷新目录」或 `--refresh` 会立即请求。网络失败时，有同一地址的有效缓存就显示「目录可能不是最新」（`stale = true`），否则显示失败原因，可以重试。

## 投稿和构建

向独立仓库 [NeosRain/aineo-catalog](https://github.com/NeosRain/aineo-catalog) 提交 PR。仓库存放清单、推荐方案和生成的目录索引，软件本体由上游 GitHub Release 提供。

```text
apps/
└── tool/
    ├── aineo.toml
    └── profiles/
        └── quiet.toml
index.json
```

每份 `apps/<id>/aineo.toml` 沿用[软件清单](manifest.md)的结构。ID 必须与文件夹名一致。示例中的仓库名仅用于演示。

```toml
id = "tool"
name = "Tool"
description = "示例软件"
category = "开发"
tags = ["编辑器"]
homepage = "https://github.com/owner/tool"

[run]
program = "tool.exe"
cwd = "app"

[source]
kind = "github-release"
repo = "owner/tool"
# asset = "tool-win-x64.zip"
# entry = "tool.exe --quiet"
```

- `source.kind` 必须为 `github-release`，`source.repo` 必填，使用 `owner/repo`。省略 `tag`、`sha256` 或写空字符串，省略 `verified` 或填 `false`。
- 可用 `source.asset` 指定 Release 文件名，用 `source.entry` 指定入口命令，分别对应安装器的 `--asset` 和 `--entry`。省略时由安装器自动选择。清单仍要有合法的 `[run]`，实际入口由安装器确定，优先用本体自带的清单。
- 可添加 `[[config]]`、`[[setting]]`、`[[toggle]]`、`[[action]]`、`[api]`、`tray`、`category`、`tags`、`description` 和 `homepage`。详见[接入规范](integration.md)。

在目录仓库根目录执行以下命令。第一条只校验，第二条重新校验后按 ID 排序并写入 `index.json`。校验失败会指出文件，命令返回非零退出码。

```text
aineo catalog check .
aineo catalog build .
```

索引格式如下。示例清单使用 UTF-8、LF 换行，末尾有一个换行符。`manifest_sha256` 按文件原始字节计算，改动换行也要重新生成索引。

```json
{
  "version": 1,
  "apps": [
    {
      "id": "tool",
      "name": "Tool",
      "description": "示例软件",
      "category": "开发",
      "tags": ["编辑器"],
      "homepage": "https://github.com/owner/tool",
      "repo": "owner/tool",
      "manifest": "apps/tool/aineo.toml",
      "manifest_sha256": "ec3b8593e27dc1e9d41514322fba6c2ea962ac5d8960c5b4647eee0267173a91"
    }
  ]
}
```

未填主分类或主页时，相应字段为 `null`。未填标签时为 `[]`。可选的 `asset` 和 `entry` 只在指定时出现。

## 推荐方案

可选的 `apps/<id>/profiles/*.toml` 使用[配置方案格式](manifest.md#配置方案)。`catalog check` 和 `catalog build` 会解析每份方案，检查版本及 `app` 是否与软件文件夹名一致。投稿前核对设置项 ID、选项和数值范围，移除个人信息、路径、凭据和 API 连接。

索引版本仍为 1。每个软件的 `profiles` 数组按文件路径排序。每项包括 `file`（如 `apps/tool/profiles/quiet.toml`）、`name`、`description` 和按原始字节计算的 `sha256`。旧索引省略该数组时视为空。安装软件不会自动套用方案。

在详情页点「推荐方案」，或运行 `aineo profile list tool` 查看列表。桌面和 MCP 只下载该软件在索引中列出的文件，先核对 SHA256，再解析并检查软件 ID。摘要不符时停止，请刷新目录后重新核对。

## 安装校验

客户端先核对目录清单的 SHA256 和索引条目，再下载最新 Release 并核对 GitHub 提供的资产 SHA256。缺少可校验的 Release 或校验失败时终止安装。目录安装不回退到 Git 克隆，也不提供跳过校验选项。

安装器在暂存目录中合并接入声明，保留实际安装生成的 `run`、`source` 和版本，写入顶层 `catalog = "tool"` 后再发布。失败时清理暂存内容，保留原有 `config/`。后续更新沿用 `aineo update`。
