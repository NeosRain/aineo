# desktop-settings 交付报告

**状态：完成。** 六个指定场景全部通过。工作区全量测试仍有三个停止进程的场景失败，门禁和真机验收由主会话执行。

## 改动文件

以下源码路径相对 `apps/desktop/`。

| 文件 | 改动 |
| --- | --- |
| `src-tauri/src/api.rs` | 包装十个 core 接口，为备份补充元数据，并加入临时根目录测试。 |
| `src-tauri/src/main.rs` | 通过已有的 blocking 封装注册设置命令，另加无路径参数的 open_home。 |
| `src/model/settings.ts` | 定义视图类型、开关映射、值转换、区块显隐、重启判断和份数校验。 |
| `src/model/settings.test.ts` | 增加五个前端场景，覆盖非法数字、同名异型选项和备份份数边界等。 |
| `src/Detail.tsx` | 在基本信息下按需加载软件设置，并把重启交给现有操作流程。 |
| `src/SoftwareSettings.tsx` | 渲染四类区块，处理写入、部分开启、重启确认、操作进度与输出。 |
| `src/ConfigDialog.tsx` | 实现等宽原文编辑、保存错误留窗、备份列表与确认还原。 |
| `src/App.tsx` | 接入备份份数、打开根目录和三个预留分组，串联停止和启动。 |
| `src/runState.ts` | 将可能查询运行状态的写入接入现有请求队列。 |
| `src/i18n.ts` | 集中新增中文文案。 |
| `src/style.css` | 调整设置行、半选开关、对话框和偏好页样式，避免通用按钮样式覆盖 Fluent 控件。 |

另按要求写入 `openspec/changes/desktop-settings/report.md`。未改 core、依赖、版本、旧测试期望或其他文档，未提交或推送。

## 关键决定与理由

- 保留现有根目录和版本展示。打开根目录由后端取 Home，规范化并确认是文件夹，前端不能指定任意路径。
- core 的备份列表只含文件名。桌面端只读取 core 已列出的文件，复核规范路径后显示文件修改时间和字节数。自动备份、格式校验和还原仍由 core 处理。
- 份数默认值取自 core。桌面端表单和命令均限制写入 1–100，读取已有偏好不自动改写。下拉选项用索引区分，提交原始类型。
- 设置、原文和还原操作只根据返回的 needs_restart 询问。确认后先停止，成功再启动，避免停止失败时重复启动。组合开关失败后重读实际状态，保留错误提示。
- 设置区按需加载，生产构建主包从 551.88 kB 降至 450.20 kB。

## 测试

前端依次验证开关、四类值、重启判断、区块显隐和份数校验。Rust 测试通过 tempfile 临时根目录调用十个包装接口，检查缺失配置、错误原文未覆盖、写入、备份大小、还原、开关、未知操作和偏好持久化。

### 红

在 apps/desktop 下运行 `node node_modules/vitest/vitest.mjs run --pool=threads src/model/settings.test.ts`，退出码 1。默认进程池先遇到 `EPERM, syscall: 'spawn'`，改用线程池后得到以下业务测试输出（节选，省略绝对路径）。

```text
 FAIL  src/model/settings.test.ts [ src/model/settings.test.ts ]
Error: Cannot find module './settings' imported from …/src/model/settings.test.ts
 ❯ src/model/settings.test.ts:2:1
 Test Files  1 failed (1)
      Tests  no tests
```

`cargo test -p aineo-desktop 设置命令返回core结构`，退出码 1，节选如下。

```text
error[E0425]: cannot find function `get_prefs` in this scope
   --> apps\desktop\src-tauri\src\api.rs:195:20
error[E0425]: cannot find function `app_settings` in this scope
   --> apps\desktop\src-tauri\src\api.rs:199:18
error: could not compile `aineo-desktop` (bin "aineo-desktop" test) due to 15 previous errors
```

### 绿

在 apps/desktop 下运行 `node node_modules/vitest/vitest.mjs run --pool=threads --reporter=verbose`，退出码 0，节选如下。

```text
 ✓ src/model/settings.test.ts > 开关状态映射 3ms
 ✓ src/model/settings.test.ts > 设置项值的显示与解析 1ms
 ✓ src/model/settings.test.ts > 是否询问重启 0ms
 ✓ src/model/settings.test.ts > 无适配时不显示设置区 0ms
 ✓ src/model/settings.test.ts > 备份份数校验 0ms
 Test Files  3 passed (3)
      Tests  12 passed (12)
```

`cargo test -p aineo-desktop` 退出码 0，节选如下。

```text
running 5 tests
test api::tests::设置命令返回core结构 ... ok
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.07s
```

`cargo fmt --all`、`cargo fmt --all -- --check`、`cargo clippy --all-targets -- -D warnings`、`git diff --check`、`tsc --noEmit`、`vite build` 均退出 0。

## 风险与未验证项

- `cargo test` 退出 1。沙箱外重跑的审批请求失败，工具仅返回 `approval request failed`。继续在沙箱内运行 `cargo test --no-fail-fast --quiet`，退出 1，130 项通过，3 项失败。三处均为 `taskkill exit code: 1 ERROR: Access denied`，未修改这些测试或停止逻辑。

  | 测试目标 | 失败场景 |
  | --- | --- |
  | aineo-cli / cli | 后台启动和停止同步到列表和详情 |
  | aineo-cli / mcp | 启动读日志再停止 |
  | aineo-core / launch | 停止运行中的软件 |

- core 可通过进程开关识别外部启动的软件并返回需要重启，但 stop 依赖 aineo 的运行记录。缺少记录时会提示停止失败，不强杀外部进程。
- 依分工未运行 `cargo xtask gate`、GUI 截图及「平板摄像头」「双击隐藏」真机走查。Fluent 交互、管理员权限提示、实际重启与操作输出仍需主会话验收。

## 待确认术语 / 需要设计决策的问题

无。
