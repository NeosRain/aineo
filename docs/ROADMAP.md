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
| M6 | 跨平台：macOS / Linux。先让 CI 三平台编译、核心与 CLI 测试通过；再按系统补开机自启（launchd / systemd）、`install.sh`、链接登记；迁移/COM/UAC 仅 Windows | 用户已要（2026-12-20），待拷问 |
| M7 | 遥控：手机 App（Tauri 移动端，复用界面）和聊天机器人（如 QQ 机器人）远程操作电脑上的 aineo；需先定连接方式（局域网/中转）、身份验证、可远程执行的操作白名单 | 用户已要（2026-12-20），待拷问 |
| 以后 | 网页目录、评分评论、社区 | |
