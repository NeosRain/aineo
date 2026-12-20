# single-instance 交付报告（#009）

**状态：部分完成**。桌面端实现和回归测试已完成。门禁受权限限制，真机验收待主会话执行。

## 改动文件

- `apps/desktop/src-tauri/src/main.rs` 首先注册单实例插件，新增参数判断、唤起回调和回归测试。
- `apps/desktop/src-tauri/src/tray.rs` 首次启动共用参数判断，向父模块开放已有的主窗口显示函数。
- `openspec/changes/single-instance/report.md` 记录实现取舍和验证结果。

## 关键决定与理由

源码中首次启动判断位于 `tray::setup`。保留 `args_os().skip(1)`，转换为字符串后交给 `should_show` 精确匹配独立参数，避免路径中含有 `--tray` 时误判。再次启动时有该参数就保持窗口原状，否则复用 `tray::show` 显示、取消最小化并聚焦，失败时输出中文错误。第二个实例由插件退出。保留构建 Tauri 前的 `elevated` 分支，避免拦截提权迁移。未改依赖、权限、CLI 或 MCP。

## 测试

`再次启动是否唤起窗口` 覆盖空参数、路径含 `--tray`、单独传入 `--tray`、路径后追加 `--tray`。

### 红

`cargo test -p aineo-desktop 再次启动是否唤起窗口 --quiet` 退出码 1，首次失败摘录

```text
error[E0432]: unresolved import `super::should_show`
   --> apps\desktop\src-tauri\src\main.rs:422:9
    |
422 |     use super::should_show;
    |         ^^^^^^^-----------
    |                |
    |                no `should_show` in the root
```

### 绿

`cargo test -p aineo-desktop 再次启动是否唤起窗口` 退出码 0

```text
test tests::再次启动是否唤起窗口 ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 5 filtered out; finished in 0.00s
```

`cargo test -p aineo-desktop` 退出码 0

```text
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.07s
```

`cargo fmt --all` 和 `git diff --check` 通过。门禁内前端构建、格式检查、工作区全目标 Clippy 均通过。另跑 `pnpm.cmd --dir apps/desktop exec vitest run --pool=threads`，6 个文件共 23 项通过。

## 风险与未验证项

`cargo xtask gate` 两次退出码均为 1。Vitest 默认进程模式报 `spawn EPERM`。工作区测试在 CLI 用例「后台启动和停止同步到列表和详情」因 `taskkill` 返回 `Access denied` 中断。写回执时报 `拒绝访问。 (os error 5)`，未生成回执。沙箱外重跑审批请求失败。

主会话仍需在有权限的环境重跑门禁，并在真机确认连续启动后只有一个桌面进程和托盘图标，普通启动能唤起隐藏或最小化的窗口，带 `--tray` 不打扰当前窗口。

## 待确认术语 / 需要设计决策的问题

无。
