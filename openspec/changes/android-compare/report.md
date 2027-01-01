# 安卓改前改后对比

### 红

pnpm --dir apps/desktop test -- AndroidCompare 退出 1，Cannot find module './model/androidCompare'。

### 绿

- Android 4 文件 11 项全部通过。完整门禁退出 0，GATE PASSED，前端 111 项、QQ 隔离 80 项。回执 work/gates/20270101T162527-ai-android-compare/receipt.json。
- 无窗口生产前端模拟帧验收退出 0，PASS rotate resize split replacement reset annotation project and device isolation, zero control messages。核对了 400×800 和 800×1600 两侧的像素，横竖切换提示、拖出边界、键盘切换、替换清除、原图固定、历史截图与控制隔离。截图 work/project-hub-qa/compare-split.png。
- release 构建退出 0，核对内嵌入口与试用版 SHA256 一致。仅构建本地试用版，未启动桌面应用或连接实体设备。
