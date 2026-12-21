# 010 登记时 --entry 里的 Windows 反斜杠被吞掉
- 版本/设备：0.1.0 · NeosPC
- 复现：1. `aineo register D:\app\SnowShot --id snowshot --entry 'bin\snow_shot.exe'` 2. 看 `apps\snowshot\aineo.toml`
- 期望 / 实际：期望 program = 'bin\snow_shot.exe'；实际 program = "binsnow_shot.exe"，且登记成功不报错
- 模块：crates/aineo-core/src/registry.rs `resolve_entry`
- 根因：用 shell_words（POSIX 规则）拆 --entry，反斜杠被当成转义符；Windows 命令行规则里反斜杠只在引号前才有特殊含义
- 关联：install 的 entry（目录条目）走同一个函数

修复：ac50321 · 测试：aineo_core::registry::tests::入口保留反斜杠、tests/cli.rs::命令行登记保留入口反斜杠 · 版本：main
