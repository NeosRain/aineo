# 002 清单里的本地路径带 `\\?\` 前缀

- 版本 / 系统：main@1a1baa9 · Windows 11
- 复现：1. `aineo register D:\kaifa\projects\hotkey-hint\dist` 2. 查看 `apps/hotkeyhint/aineo.toml`
- 期望 / 实际：期望 `path = 'D:\kaifa\projects\hotkey-hint\dist'`；实际 `'\\?\D:\kaifa\...'`（`run.cwd` 同样）
- 证据：2026-12-19 桌面界面冒烟时的清单内容
- 模块：`crates/aineo-core/src/registry.rs` 的 register（`canonicalize` 在 Windows 上返回扩展长度路径）
- 根因：直接把 `canonicalize()` 结果写进清单
- 状态：已修（fix-paths-assets）
- 测试：`registry::tests::清单路径不带扩展前缀`、`registry::tests::软件文件夹路径不带扩展前缀`
- 关联：
- 修法方向（待规格）：写清单前去掉 `\\?\`（可用 dunce 或自写），只在比较/越界检查时用规范化路径；详情面板和 `aineo info` 显示的也是这个值
