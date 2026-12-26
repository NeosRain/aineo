# detail-groups-ui 交付报告

## 状态

完成。规格 13 个场景全部通过。工作树分支为 `ai/detail-groups-ui`。未加依赖、改版本、提交或推送。按分工，`cargo xtask gate` 由主会话执行。

## 改动文件

下表中同一目录下的文件共用路径前缀。

| 目录 | 文件 | 改动 |
|---|---|---|
| `crates/aineo-core/src/` | `lib.rs` | 导出界面模块。 |
| 同上 | `ui.rs` | 新增 TCP 探测、按需启动、等待就绪、打开网址和测试。 |
| 同上 | `manifest.rs` | 新增可选 Ui、三种 group 声明、校验和兼容性测试。 |
| 同上 | `settings.rs` | 设置项和操作视图返回分组，设置项保留清单顺序，补充两项测试。 |
| 同上 | `toggle.rs` | 开关视图返回分组，假 Host 可在启动时绑定测试端口。 |
| 同上 | `tray.rs` | 声明界面的软件常驻菜单，首项可打开界面。 |
| 同上 | `tray/tests.rs` | 验证未托管且未运行的软件可从托盘打开界面。 |
| 同上 | `registry.rs` | 登记构造清单时初始化空界面。 |
| 同上 | `install.rs` | 初始化空界面，从软件目录安装时复制已校验的界面声明。 |
| 同上 | `catalog/tests.rs` | 使用本机模拟下载验证安装后保留界面地址。 |
| 同上 | `guide.rs` | 示例解析测试增加第三份完整清单 collector，原两份继续验证。 |
| `crates/aineo-cli/` | `src/main.rs` | 增加 open 命令、系统网址打开方式和 info 文本输出。 |
| 同上 | `tests/cli.rs` | 验证缺少界面时的错误及 info 的文本和 JSON。 |
| `apps/desktop/src-tauri/src/` | `api.rs` | AppView 返回 ui 布尔值，桌面和托盘共用打开函数。 |
| 同上 | `main.rs` | 注册只接收软件 ID 的异步 open_ui 命令。 |
| 同上 | `tray.rs` | 绑定原生菜单命令，允许未托管软件打开界面。 |
| `apps/desktop/src/` | `App.tsx` | 根据软件和操作跟踪打开进度，完成后刷新状态。 |
| 同上 | `Detail.tsx` | 调整主按钮，把原有功能分别放进「更多」和「技术信息」。 |
| 同上 | `SoftwareSettings.tsx` | 渲染卡片、紧凑操作及输出，按软件记忆展开状态，错误和接管提示强制展开。 |
| 同上 | `model/apps.ts` | 同步 AppView 的 ui 字段。 |
| 同上 | `model/apps.test.ts` | 为旧测试样本补充 ui 为 false。 |
| 同上 | `model/settings.ts` | 增加分组、摘要和展开规则纯函数。 |
| 同上 | `model/settings.test.ts` | 覆盖 3 个前端场景及跨配置文件的顺序。 |
| 同上 | `i18n.ts` | 集中维护按钮、进度、摘要和存储错误文案。 |
| 同上 | `style.css` | 用现有深浅色变量实现卡片标题、紧凑行、按钮换行和输出布局。 |
| `docs/` | `manifest.md` | 说明可选字段、兼容性、打开流程并提供完整清单。 |
| 同上 | `integration.md` | 增加接入示例、布尔设置选型、托盘行为与验证命令。 |
| `openspec/changes/detail-groups-ui/` | `report.md` | 记录实现、决策和验证证据。 |

## 关键决定与理由

- 先探测端口。可连时直接调用打开函数，不查运行状态、不记动态。不可连时通过已有运行状态判断是否需要调用 Host::launch，只有实际启动尝试记 launch 动态。按场景 6，只有本次启动且 auto_open 为 true 时才省略打开网址。未改进程识别、Host 进程方法或设置写入逻辑。
- 保留主页原有校验。界面地址共用 HTTP(S) 和主机规则，另拒绝凭据、无效端口和无效方括号 IPv6。解析主机名和 TCP 探测共用 30 秒期限，单次连接最多 1 秒。Windows CLI 使用系统目录的 rundll32.exe 和独立网址参数。
- 核心按配置文件返回设置项，可能打乱跨文件顺序。SettingView 新增从 0 开始的 order，前端据此恢复清单顺序。CLI/MCP 设置 JSON 也会带上此字段。未分组的操作单独展示，只有这类操作时按「无卡片」规则展开「更多」。
- 折叠后保持内容挂载，保留输出并监听子组件的警告。强制展开不改写偏好。localStorage 读取失败使用默认值，写入失败时记录警告，当前页仍能在内存中切换。
- 小范围越界涉及三处。install.rs 除了补构造字段，还需复制软件目录中的 ui，否则安装后声明丢失。catalog/tests.rs 为此增加独立安装用例。guide.rs 原测试固定要求两份示例，本次规格明确新增完整示例，现按三个 ID 逐一解析。registry.rs 仅补构造字段。

## 测试

按规格先写 10 个 Rust 场景和 3 个前端场景，另测 CLI、跨文件顺序、目录安装、主机名解析和浏览器错误传递。打开流程使用临时目录、本机临时端口、假 Host 和回调，不启动真实软件或浏览器。下列输出为摘录，省略本机路径。

### 红

`cargo test -p aineo-core --lib -- 界面 分组 服务可用 服务未起 运行中未就绪` 退出码 1。新模块最初用返回未实现错误的函数占位，以便各场景都能执行。

```text
running 10 tests
test manifest::tests::拒绝无效的界面地址和分组 ... FAILED
test ui::tests::没有界面地址时报错 ... FAILED
test settings::tests::设置视图带分组 ... FAILED
test manifest::tests::旧清单没有界面和分组照常解析 ... FAILED
test ui::tests::界面一直连不上时报错 ... FAILED
test ui::tests::服务可用时直接打开 ... FAILED
test ui::tests::服务未起时先启动再打开 ... FAILED
test tray::tests::有界面的软件总在托盘列出 ... FAILED
test ui::tests::运行中未就绪时只等待 ... FAILED
test ui::tests::软件自己打开界面时不重复打开 ... FAILED
test result: FAILED. 0 passed; 10 failed; 0 ignored; 0 measured; 216 filtered out; finished in 0.02s
```

前端默认进程池首次受沙箱限制报 spawn EPERM，未执行用例。允许创建测试进程后，在 `apps/desktop` 运行 `npm.cmd test -- src/model/settings.test.ts`，退出码 1。

```text
FAIL  src/model/settings.test.ts > 按首次出现的顺序分组
TypeError: groupSettings is not a function
FAIL  src/model/settings.test.ts > 收起时显示摘要
TypeError: groupSummary is not a function
FAIL  src/model/settings.test.ts > 默认展开与记住展开状态
TypeError: isExpanded is not a function
Tests  3 failed | 7 passed (10)
```

补充场景首次失败输出摘录，各命令退出码均为 1。

```text
命令行查看和打开界面 --- FAILED
assertion failed: String::from_utf8_lossy(&output.stderr).contains("没有声明界面地址")
test settings::tests::设置视图保留跨文件的声明顺序 ... FAILED
  left: Null
 right: 1
FAIL  src/model/settings.test.ts > 交错声明的设置按清单顺序分组
AssertionError: expected [ '甲', '乙' ] to deeply equal [ '乙', '甲' ]
test catalog::tests::目录安装保留界面地址 ... FAILED
called `Option::unwrap()` on a `None` value
test guide::tests::接入规范示例清单都能解析 ... FAILED
  left: 3
 right: 2
```

全量回归中，沙箱拒绝既有后台启停测试的 taskkill。获准重跑后发现共享目录清单改动会影响固定摘要测试，已将新增声明移至独立用例，原摘要期望保持不变。

### 绿

`cargo test -p aineo-core --lib -- 界面 分组 服务可用 服务未起 运行中未就绪 主机解析后 设置视图保留 接入规范示例 生成目录索引` 退出码 0。

```text
running 15 tests
test manifest::tests::拒绝无效的界面地址和分组 ... ok
test guide::tests::接入规范示例清单都能解析 ... ok
test ui::tests::没有界面地址时报错 ... ok
test settings::tests::设置视图保留跨文件的声明顺序 ... ok
test settings::tests::设置视图带分组 ... ok
test manifest::tests::旧清单没有界面和分组照常解析 ... ok
test ui::tests::服务可用时直接打开 ... ok
test tray::tests::有界面的软件总在托盘列出 ... ok
test catalog::tests::生成目录索引 ... ok
test catalog::tests::目录安装保留界面地址 ... ok
test ui::tests::主机解析后逐个尝试且保留网址 ... ok
test ui::tests::软件自己打开界面时不重复打开 ... ok
test ui::tests::服务未起时先启动再打开 ... ok
test ui::tests::界面一直连不上时报错 ... ok
test ui::tests::运行中未就绪时只等待 ... ok
test result: ok. 15 passed; 0 failed; 0 ignored; 0 measured; 214 filtered out; finished in 1.54s
```

`cargo test -p aineo-cli --test cli 命令行查看和打开界面` 与前端 `node node_modules/vitest/vitest.mjs run --pool=threads src/model/settings.test.ts --reporter=verbose` 均退出 0。

```text
test 命令行查看和打开界面 ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 31 filtered out; finished in 0.22s
✓ src/model/settings.test.ts > 按首次出现的顺序分组 1ms
✓ src/model/settings.test.ts > 交错声明的设置按清单顺序分组 0ms
✓ src/model/settings.test.ts > 收起时显示摘要 0ms
✓ src/model/settings.test.ts > 默认展开与记住展开状态 0ms
Tests  11 passed (11)
```

全量检查均退出 0。

| 命令 | 结果 |
|---|---|
| `cargo test -q` | 326 项通过，0 失败，其中核心 229 项。 |
| `cargo fmt --all`、`cargo fmt --all -- --check` | 格式化及检查通过。 |
| `cargo clippy --all-targets -- -D warnings` | 工作区检查通过。 |
| `node node_modules/vitest/vitest.mjs run --pool=threads --maxWorkers=2` | 11 个文件，40 项通过。 |
| `npm.cmd run build` | TypeScript 和 Vite 生产构建通过。 |
| `git diff --check` | 无空白错误。 |

在临时根目录分别加载两份文档示例，`aineo info collector --json` 均退出 0，返回 `{"url":"http://127.0.0.1:18764/","auto_open":false}`。

## 风险与未验证项

- 未实机点击桌面、托盘或调用默认浏览器，未在 WebView 中验收深浅色、键盘和读屏效果。未运行主会话负责的 `cargo xtask gate`。
- 全量测试中出现 SO_KEEPALIVE 提示，相关测试通过。Vite 提示主包压缩前为 572.58 kB，超过 500 kB 警告阈值。
- TCP 可连只表示端口可用，不验证 HTTP 响应、登录或证书。

## 待确认术语 / 需要设计决策的问题

无。

## 主会话审查补充

- 合入 `entry-args-match` 后只有 `toggle.rs` 的假 Host 字段冲突，两边都保留。
- 处理中状态按软件记录，打开一个软件的界面时其他软件照常可用。删除无人使用的 `sections` 和它的测试。修掉两行里误画的短横线。
- 走查：真实构建的界面加核心输出的真实数据，无头浏览器截图 8 个场景（默认、全展开、正在打开、无设置、配置损坏、最小窗口、未分组、打开时换软件），没有横向溢出，与样图一致。
- 真实进程：自建 venv 样例，入口拉起服务后退出。只有同解释器的无关软件在跑时判为未运行，停止不影响它；`aineo open` 启动后等到端口就绪才返回；用 `process_args` 指向服务脚本的开关能反映服务状态，关闭后服务进程全部结束，无关软件仍在。
- 发现原有问题：调用方捕获输出时，`aineo run` 和 `aineo open` 会等到软件退出才返回（软件继承了调用方的管道）。另行登记，不在本单修。
