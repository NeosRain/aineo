# 007 系统命令的报错是乱码
- 版本/设备：main cc5af3d · NeosPC · 中文 Windows（OEM 代码页 936）
- 复现：1. 关掉「双击任务栏隐藏」的开关（schtasks 失败） 2. 看报错
- 期望 / 实际：期望看到中文原因（如「拒绝访问」）；实际显示「����: �����?�」
- 证据：work/shots/issue-007-008.png
- 模块：crates/aineo-core/src/toggle/system.rs `execute`（migrate、tray 也复用）
- 根因：schtasks/reg/taskkill 用 OEM 代码页（GBK）输出，代码按 UTF-8 `from_utf8_lossy` 解码
- 关联：#008

修复：7d43de0 · 测试：aineo_core::oem::tests::按OEM代码页解码 · 版本：main
