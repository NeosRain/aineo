# fix-status-a11y 交付报告

## 状态

部分完成。#004、#005 的代码和七组场景已完成，新增测试全绿。Rust 全量测试 141 项中 138 项通过，3 项已有的停止用例被 Windows 拒绝。门禁和真机验收由主会话执行。

## 改动文件

| 路径 | 改动 |
|---|---|
| `crates/aineo-core/src/launch.rs` | 共用入口解析，增加可注入 Host 的状态与停止接口、系统目录排除、外部标记和五个场景测试。 |
| `crates/aineo-core/src/toggle.rs` | 为 Host 增加外部进程查询和停止进程树的默认方法，假 Host 可按路径匹配。 |
| `crates/aineo-core/src/toggle/system.rs` | 真实 Host 按完整路径查询 PID 和启动时间，在 Windows 用 taskkill 结束外部进程树。 |
| `crates/aineo-core/src/settings.rs` | 重启判断使用同一个 Host 查询运行状态，补无进程开关的回归测试。 |
| `crates/aineo-cli/src/main.rs` | 列表和详情 JSON 返回 external，列表继续逐项收集错误。 |
| `crates/aineo-cli/tests/cli.rs` | 测试真实外部进程、同名不同路径、过期记录和新增 JSON 字段。 |
| `crates/aineo-cli/tests/mcp.rs` | 校验列表和详情的 external 字段。 |
| `crates/aineo-mcp/src/lib.rs` | list_apps 和 get_app 从同一次状态查询取 running 和 external。 |
| `apps/desktop/src-tauri/src/api.rs` | 列表和详情共用的 AppView 输出 external，补充断言。 |
| `apps/desktop/src/model/apps.ts` | 扩展 AppView，集中生成按钮名称属性和状态文案。 |
| `apps/desktop/src/model/apps.test.ts` | 校验 11 个按钮名称及未运行、内部启动、外部启动三种文案。 |
| `apps/desktop/src/i18n.ts` | 增加「（外部启动）」文案。 |
| `apps/desktop/src/App.tsx` | 导航和视图切换共用名称属性，卡片与列表传入完整状态。 |
| `apps/desktop/src/Detail.tsx` | 关闭、更多和启停按钮共用名称属性，详情显示外部启动标记。 |
| `apps/desktop/src/style.css` | 外部启动的软件允许状态标签换行，避免窄卡片挤压启停按钮。 |
| `openspec/changes/fix-status-a11y/report.md` | 记录本次实现、验证输出和未验证项。 |

## 关键决定与理由

- 本次接手时分支为 `ai/fix-status-a11y`，工作树干净，tasks.md 末尾无补充意见。未添加依赖，未改版本、BUGS 或范围外实现文件，未提交或推送。
- 登记代码已将原地登记的绝对来源目录、拷贝登记的相对本体目录写入 `run.cwd`。沿用启动时的工作目录和 PATH 查找规则。有效记录优先，过期记录清理后再查外部，损坏的记录继续报错。
- 对入口路径及 Windows 系统目录进行规范化，按目录层级排除系统程序。外部识别只接受完整路径，保留进程开关原有的按名称回退行为。多进程时选最早启动者，时间相同时选较小 PID，停止该进程及其子进程。
- 重启判断保留原有进程开关判断，以兼容开关单独指定其他程序的清单。仅按规格第 5 条给 CLI 和 MCP 原有完整 JSON 期望补入 external。
- 桌面未安装 `@testing-library/react` 和 `jsdom`，按 tasks.md 用纯函数测试同一个 i18n key 生成的 title 和 aria-label。默认 Vitest 子进程出现 `spawn EPERM`，使用线程池完成验证。

## 测试

### 红

首次有效失败输出节选。核心接口尚不存在时编译失败，补齐接口后系统目录场景也复现了误判。

```text
cargo test -p aineo-core --lib launch::tests
error[E0425]: cannot find function `try_status_with_host` in this scope
error[E0026]: variant `launch::RunState::Running` does not have a field named `external`
error[E0425]: cannot find function `stop_with_host` in this scope

test launch::tests::系统通用程序不做外部匹配 ... FAILED
  left: Running { pid: 42, started_at: 0, external: true }
 right: Stopped

cargo test -p aineo-core --lib 外部运行时改重启项提示重启
test settings::tests::外部运行时改重启项提示重启 ... FAILED
assertion failed: result.needs_restart
core red=101

cargo test -p aineo-cli --test cli 列表输出外部启动标记
test 列表输出外部启动标记 ... FAILED
  left: Null
 right: true
cli red=101

node node_modules/vitest/vitest.mjs run --pool=threads src/model/apps.test.ts
 FAIL  src/model/apps.test.ts > 图标按钮都有aria-label
TypeError: iconButtonProps is not a function
 FAIL  src/model/apps.test.ts > 运行状态区分外部启动
TypeError: statusLabel is not a function
      Tests  2 failed | 6 passed (8)
```

### 绿

以下定向命令均退出 0，输出节选如下。

```text
cargo test -p aineo-core --lib launch::tests
test launch::tests::停止外部进程被拒提示需要管理员 ... ok
test launch::tests::系统通用程序不做外部匹配 ... ok
test launch::tests::停止外部进程 ... ok
test launch::tests::外部启动的进程算运行中 ... ok
test launch::tests::aineo启动的进程不算外部 ... ok

cargo test -p aineo-core --lib 重启
test settings::tests::外部运行时改重启项提示重启 ... ok
test settings::tests::重启项在运行时提示需要重启 ... ok

cargo test -p aineo-cli --test cli 外部启动
test 不把其他目录的同名进程算作外部启动 ... ok
test 列表输出外部启动标记 ... ok

node node_modules/vitest/vitest.mjs run --pool=threads --reporter=verbose
 ✓ src/model/apps.test.ts > 图标按钮都有aria-label 3ms
 ✓ src/model/apps.test.ts > 运行状态区分外部启动 0ms
 Test Files  3 passed (3)
      Tests  14 passed (14)
```

`cargo fmt --all`、`cargo fmt --all -- --check`、`cargo clippy --all-targets -- -D warnings`、`git diff --check`、桌面 `tsc --noEmit` 和 `vite build` 均退出 0。

### 全量测试与限制

`cargo test --no-fail-fast -q` 退出 101。以下三项均在已有 run.json 的停止路径上失败，已省略临时目录。

```text
后台启动和停止同步到列表和详情 --- FAILED
启动读日志再停止 --- FAILED
停止运行中的软件 --- FAILED
停止软件「demo」失败：taskkill exit code: 1 ERROR: Access denied
error: 3 targets failed:
    `-p aineo-cli --test cli`
    `-p aineo-cli --test mcp`
    `-p aineo-core --test launch`
```

## 风险与未验证项

- 沙箱外重跑测试和单独的双进程停止验证均未获批准，工具仅返回 `approval request failed`。真实进程识别通过 CLI 验证，外部进程停止成功及拒绝由假 Host 验证，真实停止成功尚未验证。
- 外部状态按程序路径判断。多个软件共用系统目录外的同一解释器时，仅靠入口路径无法区分它们。没有读取到完整进程路径时不会匹配。
- `cargo xtask gate` 按分工未运行，无门禁回执。平板摄像头真机状态及 UI 自动化按角色和名称定位「设置」「关闭」待主会话验收。

## 待确认术语 / 需要设计决策的问题

无。
