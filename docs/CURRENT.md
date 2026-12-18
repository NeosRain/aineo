# 当前进度

| 项 | 状态 | 说明 |
|---|---|---|
| 工作流 | 可用 | `cargo xtask gate/worktree/dispatch/status/land`；DeepSeek 接力、换号续跑暂未接 |
| 核心库 | registry、launch、github-install 已合入 | M1 完成；待修 #001 |
| CLI | list / info / register / uninstall / run / stop / install / update / version | 支持 --json |
| 远端仓库 | 未建 | 建好后 `git remote add origin …`，land 会自动推送 |
