# 元工具中心验收

### 红

- cargo test -q -p neoflow-core --test project_hub 退出 1，cannot find function discover in module projects。
- 前端导航断言缺少「元工具中心」，推荐测试找不到 model/tools。通用技能预选测试期望 starter，实际为空。
- 内置适配技能首次创建返回资源缺失。共享组件与模拟器测试首次只发现一项。

### 绿

- 项目核心 13 项通过，前端全量 24 文件 113 项通过。neoflow dev gate 退出 0，GATE PASSED，含 QQ 桥隔离 80 项。回执 work/gates/20270102T091745-ai-tool-center/receipt.json。
- 无窗口生产前端连接隔离 CLI，连续创建两次均为 13 个工具、8 个技能。确认多端模板、关闭自动选择、取消后改目标、设备单选、双端文件、无原件路径、登记复用。输出 PASS catalog, seed, recommendation, exclusion, CLI, injection, reuse。截图 work/tool-center-qa/center.png 和 create.png。
- 本地 release 构建退出 0，核对内嵌前端入口和试用目录 SHA256。未启动真实 Agent 或设备，未测独立客户端实际触发技能。
