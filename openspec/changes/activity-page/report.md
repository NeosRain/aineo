# activity-page 交付报告

**状态为完成，验收待主会话。** 六个指定场景全部通过。全量 Rust 测试有三项因 taskkill 拒绝访问未通过。

## 改动文件

- `crates/aineo-core/src/activity.rs` 增加失败原因、筛选分页、并发写锁、裁剪和三个场景测试。
- `crates/aineo-core/src/action.rs` 记录操作超时或非零退出码。
- `crates/aineo-core/src/prefs.rs` 提取字节版原子写入，裁剪可保留非 UTF-8 坏行。
- `crates/aineo-cli/src/main.rs` 标注命令行，补记软件操作，新增 activity 并整理 info 参数。
- `crates/aineo-cli/src/api.rs` 记录软件指定 API 连接的结果。
- `crates/aineo-cli/tests/cli.rs` 覆盖失败筛选、停止失败和参数展示。
- `crates/aineo-cli/tests/mcp.rs` 验证 MCP 查询来源、软件、失败和错误文本。
- `crates/aineo-mcp/src/lib.rs` 扩展 recent_activity 参数并补写 error。
- `apps/desktop/src-tauri/src/main.rs` 注册查询命令，标注界面并记录迁移和分类等操作。
- `apps/desktop/src-tauri/src/api.rs` 补记启停、登记、安装、更新和卸载。
- `apps/desktop/src-tauri/src/connections.rs` 记录指定 API 连接的结果。
- `apps/desktop/src-tauri/src/tray.rs` 在托盘执行线程标注来源。
- `apps/desktop/src/App.tsx` 接入动态页和双向导航。
- `apps/desktop/src/Detail.tsx` 展示最近五条和查看全部。
- `apps/desktop/src/Activity.tsx` 实现共享时间线、筛选、分页和可见时五秒刷新。
- `apps/desktop/src/model/activity.ts` 提供本地日期分组与操作名称映射。
- `apps/desktop/src/model/activity.test.ts` 覆盖跨年分组和未知操作名。
- `apps/desktop/src/i18n.ts` 补充筛选与结果文案。
- `apps/desktop/src/style.css` 使用现有主题变量和容器宽度适配时间线。
- `openspec/changes/activity-page/report.md` 保存交付记录。

## 关键决定与理由

- 旧 aineo 归入我自己。保留 MCP 的 mcp: 前缀、旧操作名和返回数组，展示时去前缀并翻译两套名称。CLI 文本时间沿用 Unix 秒。
- 入口补记原先只有 MCP 记录的操作，已在 core 跟踪的操作不重复写。失败原因经 OEM 解码保留前 300 字符再加省略号。操作超时和退出码可以说明失败，避免保存可能含敏感数据的子进程输出。
- 用时间和行号作排他游标。首屏边界变化时重读已展开范围。软件已卸载时显示 ID，不跳到无关软件。
- 用根目录下的 activity.lock 串行化追加和替换。超过 1 MiB 时将新行计入 5000 行，原子替换。

## 测试

### 红

首次有效运行输出节选，省去机器路径。core 和 CLI 编译或测试失败，Vitest 默认进程池遇到 spawn EPERM，改用线程池得到模块缺失。分页实现后单独确认裁剪仍失败。

```text
error[E0422]: cannot find struct, variant or union type `Filter` in this scope
error[E0425]: cannot find function `query` in this scope
error[E0609]: no field `error` on type `activity::Record`
test activity::tests::超限裁剪 ... FAILED
  left: 5101
 right: 5000
test 信息输出可读 ... FAILED
assertion failed: !text.contains("参数")
test 动态命令筛选 ... FAILED
命令参数错误：error: unrecognized subcommand 'activity'
启停失败也有动态 --- FAILED
  left: Null
 right: "stop"
FAIL  src/model/activity.test.ts [ src/model/activity.test.ts ]
Error: Cannot find module './activity'
```

### 绿

`cargo test -p aineo-core --lib activity::tests` 和 `cargo test -p aineo-cli -- 动态命令筛选 信息输出可读 启停失败也有动态 操作失败返回工具错误且服务不中断` 均退出 0。桌面目录运行 `node node_modules/vitest/vitest.mjs run --pool threads` 退出 0。

```text
test activity::tests::失败记录原因 ... ok
test activity::tests::筛选与分页 ... ok
test activity::tests::超限裁剪 ... ok
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 149 filtered out; finished in 0.06s
test 启停失败也有动态 ... ok
test 动态命令筛选 ... ok
test 信息输出可读 ... ok
test 操作失败返回工具错误且服务不中断 ... ok
Test Files  7 passed (7)
     Tests  25 passed (25)
```

已运行 `cargo fmt --all`。格式检查、`cargo clippy --all-targets -- -D warnings`、`tsc --noEmit` 和 `git diff --check` 均退出 0。

## 风险与未验证项

- `cargo test -q --no-fail-fast` 退出 1，228 通过，3 失败。后台启动和停止同步到列表和详情、启动读日志再停止、停止运行中的软件均报 `taskkill exit code: 1 ERROR: Access denied`。沙箱外重跑的审批请求失败，未放宽权限或修改旧测试。
- 文件裁剪会重排行号，跨裁剪沿用旧游标可能重复同秒记录。未做多进程压力测试。
- 按分工未运行 cargo xtask gate，未做真机浅深色截图。未新增依赖、改版本、提交或推送。

## 待确认术语 / 设计决策

规格中的“来源”指动态发起者，现有术语表同名词指软件来源。建议主会话合入时注明“动态来源”（actor / source）和“动态”（activity）。其余无。
