# 006 夜间（Windows 深色）界面错乱，整体视觉粗糙
- 版本/设备：main fdac94a · NeosPC · Windows 由 Auto Dark Mode 夜间自动切深色
- 复现：1. Windows 切到深色（或等 Auto Dark Mode 到夜间） 2. 打开 aineo-desktop
- 期望 / 实际：期望跟随系统深浅色并实时切换；实际窗口 Mica 变深而内容仍是写死的浅色文字/背景，可读性差。浅色下界面也显粗糙（标题栏被系统强调色染蓝、卡片稀疏、层次弱）。
- 证据：work/shots/app.png（浅色现状）
- 模块：apps/desktop/src/main.tsx（FluentProvider 固定 webLightTheme）、src/style.css（约 60 处写死颜色）
- 根因：没有主题层——颜色未用变量/令牌，主题未跟随 prefers-color-scheme，也无手动选择
- 关联：无

修复：d83faf7 · 测试：src/model/theme.test.ts「解析主题」、aineo_core::prefs::tests::主题偏好默认跟随系统并可保存 · 版本：main
