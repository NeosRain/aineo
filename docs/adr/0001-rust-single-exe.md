# ADR-0001 用 Rust，一个 exe

- 日期：2026-12-18 · 状态：已接受

**背景**：用户希望「一串命令就装好」，不想要 Python。启动器本身必须能一行命令装上，不能依赖运行时。

**决定**：核心库、CLI、MCP Server 用 Rust，编译成单个 exe；GUI 用 Tauri，后端复用同一个核心库。开发工作流命令也用 Rust（`cargo xtask`，只用标准库）。

**放弃的方案**：Python（要运行时、用户不喜欢）；Go + Wails（也可行，Tauri 生态和界面更好）；Electron（体积大）。
