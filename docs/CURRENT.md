# 当前进度

| 项 | 状态 | 说明 |
|---|---|---|
| 工作流 | 可用 | `cargo xtask gate/worktree/dispatch/status/land`；`--resume` 可接续中断的会话；DeepSeek 接力、换号续跑暂未接 |
| 核心库 | registry、launch、github-install、register-naming、activity 已合入 | M1 完成；#001 已修 |
| CLI | list / info / register / uninstall / run / stop / install / update / mcp / version | 支持 --json |
| MCP | `aineo mcp`（stdio），31 个工具，写操作记入 `activity.jsonl`；不经手 key、不开放不可逆操作 | 四批全部合入 |
| 桌面界面 | 方案 B「列表+常驻详情」、深浅色跟随系统、自绘标题栏、托盘中枢、API 连接、迁移、分类 | 发现页、Agent 动态为占位 |
| 待修 | 无（#001–#006 已修） | |
| 远端仓库 | 未建 | 建好后 `git remote add origin …`，land 会自动推送 |
