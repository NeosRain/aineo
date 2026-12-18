# GUI 设计（2026-12-18 用户选定）

- 风格：Windows 11 Fluent（云母背景、左导航、圆角卡片、强调色 #0067c0），字体 Segoe UI Variable / 微软雅黑 UI，图标 Segoe Fluent Icons。
- 形态：普通窗口应用；Alt+Space 快捷启动面板以后再做（参考方案 C 的大搜索框）。
- 布局：**方案 A + B 结合**——主页用 A 的卡片按标签分组（可切宫格 / 列表）；点开卡片，右侧滑出 B 的详情面板（启动 / 停止、文件夹、源码、来源与入口、运行日志、Agent 动态）。
- 页面：我的软件、发现（M4 前占位）、Agent 动态、设置（根目录、代理、GitHub Token、外观）。
- 分类：清单里的标签自动分组，用户可手动调整。
- 界面文字集中管理（i18n），先只有中文。

样图：[A](gui-option-a.png) · [B](gui-option-b.png) · [C](gui-option-c.png)
