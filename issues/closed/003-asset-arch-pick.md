# 003 Release 有多个 Windows 包时不会按本机架构挑选

- 版本 / 系统：main@37fb924 · Windows 11 x64
- 复现：`aineo install BurntSushi/ripgrep`
- 期望 / 实际：期望自动选 `ripgrep-16.0.0-x86_64-pc-windows-msvc.zip`；实际报错让用户用 --asset 从 aarch64-msvc、i686-msvc、x86_64-gnu、x86_64-msvc 四个里挑
- 证据：2026-12-19 真实 GitHub 安装冒烟
- 模块：`crates/aineo-core/src/install.rs` 的资产选择
- 根因：规格 github-install 只要求筛 Windows 资产，没规定按架构（x86_64/x64/amd64 vs aarch64/arm64 vs i686/x86/win32）和工具链（msvc 优先于 gnu）排序
- 状态：已修（fix-paths-assets）
- 测试：`install::release::tests::按本机架构和msvc挑资产`
- 关联：
- 修法方向（待规格）：按本机架构过滤，排除其它架构；剩多个时 msvc 优先于 gnu；仍多个才要求 --asset
