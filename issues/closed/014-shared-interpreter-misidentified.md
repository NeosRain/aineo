# 014 共用解释器的软件被误认为正在运行，点「停止」会结束别的软件
- 版本 / 系统：main ab2f10d（v0.1.0 之后） · Windows 11
- 复现：1. 清单入口是共用解释器 `pythonw.exe`，脚本写在 `args` 里  2. 用同一个 `pythonw.exe` 运行另一个软件的脚本  3. 查看前者的状态
- 期望 / 实际：前者未运行，应显示「未运行」并可启动 / 实际 `running=true, external=true`，详情页只有「停止」；此时停止会对无关进程执行 `taskkill /T`
- 证据：真机上「拾页」（`…/tools/desktop.py`）没启动，被认成「漫步者音量」（`volume.pyw`），两者入口都是 `pythoncore-3.15-64/pythonw.exe`
- 模块：`launch::external_process`、`toggle::system::matching_processes`、`toggle::{status,running,process}`
- 根因：识别外部进程只比对可执行文件路径，没有用入口的参数。入口 = 程序 + 参数 + 工作目录，靠参数区分的入口只比程序就不唯一。`controls=["process"]` 的开关走同一个匹配，读状态和关闭都受影响，关闭时会结束所有同解释器的进程
- 状态：已关
- 测试：见规格场景清单
- 关联：#004（当时引入按路径匹配外部进程）
修复：9d6c79e · 测试：`launch::tests::同一解释器跑别的脚本不算运行中`、`共用解释器时只停止自己的脚本`、`真实进程按脚本区分`、`别人的进程核对不了时不影响本软件`，`toggle::tests::进程开关只认自己的脚本`、`同一解释器的开关可指定另一个脚本` · 版本：main
