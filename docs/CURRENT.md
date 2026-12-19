# 当前进度

| 项 | 状态 | 说明 |
|---|---|---|
| 工作流 | 可用 | `cargo xtask gate/worktree/dispatch/status/land`；`--resume` 可接续中断的会话；DeepSeek 接力、换号续跑暂未接 |
| 核心库 | registry、launch、github-install、register-naming、activity 已合入 | M1 完成；#001 已修 |
| CLI | list / info / register / uninstall / run / stop / install / update / mcp / version | 支持 --json |
| MCP | `aineo mcp`（stdio），10 个工具，写操作记入 `activity.jsonl` | M2 完成 |
| 桌面界面 | 我的软件（卡片/宫格/列表、按标签分组）、详情面板、添加软件、设置 | M3 v1；发现页为占位 |
| 待修 | #002 清单路径带 `\\?\` 前缀；#003 资产不按本机架构挑 | |
| 远端仓库 | 未建 | 建好后 `git remote add origin …`，land 会自动推送 |
