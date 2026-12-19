# #004 不是 aineo 启动的进程，状态显示「未运行」

- 发现：2026-12-19 desktop-settings 真机走查
- 现象：平板摄像头 tabletcam.exe 正在运行（开始菜单启动），aineo 详情却显示「未运行」。
- 原因：`launch::status` 只认 aineo 自己启动时写的 `logs/run.json`；toggle 模块已有按 exe 路径找进程的能力，但没用到状态查询上。
- 影响：卡片/详情运行状态不准；改「需重启」的设置时 `needs_restart` 判断为 false，不会提示重启；停止按钮不可用。
- 修法方向：状态查询在没有 run.json 时按 `run.program` 路径找外部进程（复用 toggle 的进程查找）；外部进程能停（taskkill，被拒时给出需要管理员权限的提示）。
