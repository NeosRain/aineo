# 016 自带解释器、用 -m 启动的软件，会把同一解释器的其他脚本认成自己，停止时误停
- 版本 / 系统：main（92df7b9） · Windows 11
- 复现：1. 软件文件夹里有自己的 `.venv`，入口写成 `.venv/Scripts/python.exe -m tools.a`，不启动它  2. 用同一个 python.exe 运行无关的 `other.py`  3. 看 `aineo info`，再运行 `aineo stop`
- 期望 / 实际：显示未运行，停止不影响 other.py / 显示 `running=true, external=true`，停止时 other.py 被结束
- 证据：自建临时样例真跑，三步都复现。现有 10 个软件的清单没有这种写法
- 模块：`launch::matching::processes`
- 根因：入口参数里没有脚本文件时，如果程序在软件自己的文件夹里，就不再核对参数，同一个程序的所有进程都算自己的。这对普通软件成立（双击打开、带别的参数打开都是它），对解释器不成立
- 状态：已修（155f584）
- 测试：`launch::tests::自带解释器不认别的脚本和模块`、`launch::tests::自带解释器认得自己的模块`、`toggle::tests::开关按模块识别自带解释器`
- 关联：#014（同一模块，当时只覆盖了「参数里有脚本文件」和「程序在外面」两种情况）；`[[toggle]]` 指定解释器却没写 `process_args` 时，也会把它的所有进程算进来
