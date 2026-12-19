# desktop-v1 交付报告

**状态：完成**。10 个新增场景全部通过。工作区全量测试受限，门禁和截图由主会话验收。

## 改动文件

以下代码路径相对 apps/desktop。

- src-tauri/src/api.rs 提供列表、详情、来源位置、六项操作与 4 个临时根目录测试。
- src-tauri/src/main.rs 解析根目录、注册 Tauri 命令，在后台线程执行核心库操作并限制打开目标。
- src/model/apps.ts 实现分组、搜索、视图持久化、来源标签和稳定配色。
- src/model/apps.test.ts 覆盖前端场景 1–6。
- src/App.tsx 实现导航、三种视图、列表刷新、设置、占位页和 Toast。
- src/Detail.tsx 实现右侧面板、运行日志、操作菜单和卸载确认。
- src/AddDialog.tsx 实现本地登记和 GitHub 安装表单、提交状态与错误提示。
- src/runState.ts 将运行状态查询和启停排队，避免同时争抢核心库的非阻塞文件锁。
- src/style.css 实现半透明布局、响应式导航、卡片和面板动画。
- src/i18n.ts 集中新增中文文案。
- openspec/changes/desktop-v1/report.md 记录决策和验证证据。

## 关键决定与理由

- 规格最后一节仍为「注意」。保留原有窗口、权限和依赖，未改 crates、版本或锁文件。
- 主页采用 A，打开详情时收窄导航以给 B 的面板留空间。按首次出现顺序分组，同一标签去重，未分类置底。
- 文件夹按钮打开软件文件夹。源码按 ID 从清单解析，原地登记打开原目录，拷贝打开 app 子目录，外链仅打开 GitHub HTTPS。非 GitHub 的自定义 Git 地址会提示错误。
- 普通卸载与彻底卸载均二次确认。原地登记按核心库行为提示移除登记文件夹，保留原目录。本地和拷贝禁用更新。
- 单项扫描或状态错误单独列出，其他软件继续显示。列表每 3 秒刷新，运行中详情每 2 秒取最近 200 行，向上阅读时不强制滚到底。

## 测试

新增 Vitest 6 项覆盖分组、多标签、搜索、视图记忆、配色、来源。Rust 4 项覆盖列表与坏清单隔离、入口位置和日志截断、来源位置、中文错误。

### 红

首次 pnpm --dir apps/desktop test 退出 1，沙箱无法启动子进程。切换线程池后得到预期的缺模块错误。以下为去除本机路径的输出摘录。

```text
Caused by: Error: spawn EPERM
Test Files  no tests
Errors  2 errors

pnpm --dir apps/desktop test --pool=threads (exit 1)
FAIL  src/model/apps.test.ts [ src/model/apps.test.ts ]
Error: Cannot find module './apps' imported from …/src/model/apps.test.ts
Test Files  1 failed | 1 passed (2)

cargo test -q -p aineo-desktop (exit 1)
error[E0425]: cannot find function `list` in this scope
error[E0425]: cannot find function `detail` in this scope
error[E0433]: cannot find type `SourceLocation` in this scope
error[E0425]: cannot find function `launch` in this scope
error: could not compile `aineo-desktop` (bin "aineo-desktop" test) due to 8 previous errors; 1 warning emitted
```

### 绿

```text
pnpm --dir apps/desktop test --pool=threads (exit 0)
Test Files  2 passed (2)
Tests  7 passed (7)

cargo test -p aineo-desktop (exit 0)
test api::tests::操作失败返回中文错误 ... ok
test api::tests::列出软件含标签和运行状态 ... ok
test api::tests::详情含入口位置和日志 ... ok
test api::tests::源码位置按来源区分 ... ok
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.12s

pnpm --dir apps/desktop build (exit 0)
✓ 2147 modules transformed.
✓ built in 1.03s

cargo fmt --all --check (exit 0)
cargo clippy --workspace --all-targets -- -D warnings (exit 0)
Finished `dev` profile [unoptimized + debuginfo] target(s) in 45.78s
```

已运行 cargo fmt --all。原有字典用例包含在前端 7 项中。

## 风险与未验证项

- cargo test -q 退出 1，已有 CLI 场景「后台启动和停止同步到列表和详情」在停止测试进程时报告 taskkill exit code: 1 ERROR: Access denied，CLI 7 passed; 1 failed。后续工作区测试未全部执行。
- 默认 Vitest 进程池复跑仍报 spawn EPERM。两项沙箱外重跑申请均返回 approval request failed，未获得外部运行结果。
- 未运行 cargo xtask gate 或真实窗口截图，未手动验证系统打开操作、远程安装和启停卸载流程。

## 待确认术语 / 需要设计决策的问题

无。
