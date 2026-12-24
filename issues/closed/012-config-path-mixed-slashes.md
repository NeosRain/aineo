# 012 配置文件路径显示正反斜杠混用
- 版本/设备：0.1.0 · NeosPC · 桌面详情页
- 复现：1. 清单 `path = "%APPDATA%/HotkeyHint/settings.json"` 2. 打开详情页「设置」，或 `aineo settings hotkeyhint`
- 期望 / 实际：期望 `C:\Users\neos\AppData\Roaming\HotkeyHint\settings.json`；实际 `C:\Users\neos\AppData\Roaming/HotkeyHint/settings.json`
- 证据：work/shots/app-快捷键提示.png
- 模块：crates/aineo-core/src/settings.rs `expand` / `config_path`
- 根因：展开环境变量后直接拼接清单原文，Windows 上没有把 `/` 统一成 `\`
- 关联：无
修复：db18ebf · 测试：`settings::tests::配置路径统一反斜杠` · 版本：main
