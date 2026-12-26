# tray-groups 任务

1. 在 `crates/aineo-core/src/tray/tests.rs`（或 `tray.rs` 内 `mod tests`）按场景清单写 7 个测试，先跑 `cargo test -p aineo-core --lib tray::` 确认全红，把失败输出贴进 `report.md`。
2. 一次做一个场景，写最少实现让它变绿：
   - `Entry` 类型与分桶逻辑（场景 1-4）
   - 分组符号规则（场景 5）
   - 固定项排除在外（场景 6）
   - `tooltip()` 函数（场景 7）
3. 全绿后，改 `apps/desktop/src-tauri/src/tray.rs` 的 `native_menu()` 支持 `Entry::Group` 建二级 `Submenu`，`setup()`/`refresh()` 接上 `tooltip()`。这部分是 Tauri 菜单构建，没法在 `aineo-core` 的单元测试里覆盖，改完由主会话真机走查（开 aineo、右键托盘看分组和悬停文字）。
4. 整理代码，不改行为。
