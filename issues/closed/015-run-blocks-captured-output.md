# 015 从脚本或 Agent 里启动常驻软件，aineo run 会卡到软件退出
- 版本 / 系统：main（合入 detail-groups-ui 前后都有） · Windows 11
- 复现：1. 登记一个会一直运行的软件，例如 `pythonw.exe server.py`  2. 捕获输出运行 `aineo run <id>`，例如 PowerShell 的 `aineo run x | Out-String`、`aineo run x > out.txt`，或 Agent 的命令行工具
- 期望 / 实际：打印「已启动」后立即返回 / 调用方一直等到软件退出
- 证据：软件设为 6 秒后自己退出，用 `python.exe`、`pythonw.exe` 各测两次，调用方都等了 6.1 秒。`aineo open` 启动「入口自己就是服务」的软件时同样，等了 42 秒，正好是服务的寿命。没有捕获输出时应不受影响（未测）
- 模块：`launch::launch`
- 根因：Windows 创建子进程时，会把调用方所有可继承的句柄一起传下去。aineo 的标准输出是调用方给的管道，软件因此一直拿着管道的写端，调用方等不到结束标记。`crates/aineo-cli/tests/cli.rs` 的「后台启动和停止同步到列表和详情」里已有绕开它的注释
- 修法：aineo 一启动就把自己所有可继承的句柄改成不可继承（规格 `run-handle-leak`）。只处理三个标准句柄不够：cmd 运行带管道的命令时，会把外层的输出管道多留一份传下来，实测仍会卡住
- 状态：已关
- 测试：见规格场景清单
- 关联：MCP 的 `launch_app` 走同一个函数，软件会拿住 Agent 的管道，一并修
修复：b8df005 · 测试：`cli::捕获输出启动常驻软件立即返回`、`经cmd管道启动也立即返回`、`前台启动时输入输出照常传递`，`mcp::软件还在运行时断开立即读到结束`，`aineo_handles::tests::清理后子进程拿不到管道` · 版本：main
