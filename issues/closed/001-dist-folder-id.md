# 001 登记构建输出文件夹时，ID 和名字变成 dist

- 版本 / 系统：main@01dd535 · Windows 11
- 复现：1. `aineo register D:\kaifa\projects\hotkey-hint\dist` 2. `aineo list`
- 期望 / 实际：期望 ID `hotkeyhint`、名字 `HotkeyHint`；实际 ID 和名字都是 `dist`
- 证据：2026-12-18 冒烟测试输出「已登记：dist」「dist  dist    local」
- 模块：`crates/aineo-core/src/registry.rs` 的 register（ID / 名字取文件夹名）
- 根因：规格 registry 只规定「用文件夹名生成」，没考虑 dist / bin / release / build / out / publish 这类构建输出文件夹
- 状态：已修（register-naming）
- 测试：`registry::tests::构建输出文件夹取exe名作名字`、`registry::tests::构建输出文件夹加入口时取上级文件夹名`
- 关联：openspec/changes/archive/*-register-naming
- 修法方向（待规格）：入口是自动找到的唯一 exe 时，名字取 exe 文件名、ID 由它生成；或文件夹名是常见构建输出名时取上一级文件夹名
