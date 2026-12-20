# 路线图

每一项落地前都先拷问（grill）出场景清单，再写 openspec 规格。

| 阶段 | 内容 | 状态 |
|---|---|---|
| M0 | 仓库、工作流（xtask 门禁/派单/合入）、规则文档 | 完成 2026-12-18 |
| M1 | 核心 + CLI：清单解析、扫描列出、登记、启动、从 GitHub Release 安装（sha256 校验）、卸载 | 完成 2026-12-18 |
| M2 | MCP Server：list / get / launch / register / install / update / uninstall | 完成 2026-12-19 |
| M3 | GUI（Tauri）：软件列表、启动、详情、查看源码 | v1 完成 2026-12-19（详情面板待手动验收） |
| M4 | 在线目录仓库 `aineo-catalog` + 一行安装脚本 + `aineo://` 链接协议 | 完成 2026-12-20（首个 Release 待主仓库上 GitHub） |
| M5 | 配置方案分享与套用；更新检查 | |
| 以后 | 网页目录、评分评论、社区 | |
