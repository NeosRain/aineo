# ui-theme 交付报告（issue #006）

## 状态

完成。五个指定场景均通过。工作区 Rust 全量回归有 3 个已有的进程停止测试因 Windows 拒绝执行 taskkill 失败。门禁和真机走查由主会话执行。

## 改动文件

| 文件 | 说明 |
| --- | --- |
| `apps/desktop/src/model/theme.ts` | 新增主题偏好类型和纯函数 resolveTheme。 |
| `apps/desktop/src/model/theme.test.ts` | 覆盖三种偏好在两种系统主题下的结果。 |
| `apps/desktop/src/model/apps.ts` | 增加 pickSelected 和 listStatus，删除视图模式存储。 |
| `apps/desktop/src/model/apps.test.ts` | 增加选中和状态场景，更新图标按钮名称覆盖，移除已取消的视图模式测试。 |
| `apps/desktop/src/main.tsx` | 监听系统颜色变化，共享偏好并同步根节点、Fluent 和 Mica 主题。 |
| `apps/desktop/src/App.tsx` | 实现外观单选、自绘标题栏和紧凑列表，按可见顺序选择常驻详情。 |
| `apps/desktop/src/Detail.tsx` | 重排详情分组，把启停和更多菜单放到顶部，移除关闭按钮。 |
| `apps/desktop/src/SoftwareSettings.tsx` | 为开关、设置项、操作和配置文件分组增加独立面板。 |
| `apps/desktop/src/style.css` | 引入样图颜色令牌，统一窗口、双栏布局、表单、对话框和提示样式。 |
| `apps/desktop/src/i18n.ts` | 增加外观、窗口和详情文案，清理旧视图键。 |
| `apps/desktop/src-tauri/src/main.rs` | 注册 set_theme 并复用 core，get_prefs 通过 Prefs 序列化返回主题。 |
| `apps/desktop/src-tauri/tauri.conf.json` | 显式指定 main，关闭系统装饰并保留 Mica。 |
| `apps/desktop/src-tauri/capabilities/default.json` | 仅为 main 增加规格列出的五项窗口权限。 |
| `crates/aineo-core/src/prefs.rs` | 增加主题默认值、读写校验、保留注释的原子保存和两个测试。 |
| `crates/aineo-cli/src/main.rs` | 支持 prefs --theme，并在备份份数后输出主题。 |
| `crates/aineo-cli/tests/cli.rs` | 增加跨进程读回测试，并按规格为原完整输出断言追加默认主题行。 |
| `openspec/changes/ui-theme/report.md` | 按交付要求记录实现、测试和限制。 |

未改依赖、版本、问题索引和其他规格，未提交或推送。除指定报告外无范围外的源码或文档改动。

## 关键决定与理由

- 以设置文件保存成功后返回的偏好为准。跟随系统时窗口接收 null，手动选择时接收 light 或 dark。原生控件使用对应的 color-scheme。两套主题各 19 个原始令牌与 base.css 逐项一致，另补对话框底色、遮罩和错误色。
- 使用本地 Tauri 拖动区域内建的双击最大化，避免额外绑定双击导致切换两次。窗口按钮排除在拖动区域外。
- 默认按主分类分组，搜索框右侧的标签按钮保留原有按标签分组能力。按过滤、分组后的可见顺序选中首项，卸载成功立即移除对应行。按规格取消三种视图切换，保留已有标签和分类编辑。
- 位置的「打开」对应所示路径。登记文件夹、主页和 GitHub 来源仍走原有后端命令，重复的网址只显示一次。
- 沿用 toml_edit 和原子写入，替换主题值时复制原值的注释与空白。CLI 在执行任何偏好修改前校验主题，避免组合参数含非法主题时先修改备份份数。

## 测试

新增前端「解析主题」「默认选中与卸载后改选」「列表状态文字」，core「主题偏好默认跟随系统并可保存」「非法主题被拒绝」，CLI「设置主题偏好」。Rust 场景使用已有 tempfile 创建独立临时根目录。

### 红

首次有效运行的失败输出节选，省略本机绝对路径。Vitest 默认进程池启动报 spawn EPERM，切换内置线程池后运行。

```text
vitest run --pool=threads src/model/theme.test.ts src/model/apps.test.ts
FAIL  src/model/theme.test.ts [ src/model/theme.test.ts ]
Error: Cannot find module './theme' imported from …
FAIL  src/model/apps.test.ts > 默认选中与卸载后改选
TypeError: pickSelected is not a function
FAIL  src/model/apps.test.ts > 列表状态文字
TypeError: listStatus is not a function
Test Files  2 failed (2)
     Tests  2 failed | 10 passed (12)

cargo test -q -p aineo-core --lib 主题
error[E0609]: no field `theme` on type `Prefs`
error[E0425]: cannot find function `set_theme` in this scope
error: could not compile `aineo-core` (lib test) due to 7 previous errors

cargo test -q -p aineo-cli --test cli 设置主题偏好
设置主题偏好 --- FAILED
命令参数错误：error: unexpected argument '--theme' found
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 14 filtered out; finished in 0.07s
```

### 绿

以下命令退出码均为 0。前端在 apps/desktop 执行。

```text
vitest run --pool=threads
Test Files  5 passed (5)
     Tests  21 passed (21)

cargo test -p aineo-core --lib 主题
test prefs::tests::非法主题被拒绝 ... ok
test prefs::tests::主题偏好默认跟随系统并可保存 ... ok
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 116 filtered out; finished in 0.02s

cargo test -p aineo-cli --test cli 设置主题偏好
test 设置主题偏好 ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 14 filtered out; finished in 0.10s

cargo test -p aineo-desktop -q
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.07s

cargo clippy --all-targets -- -D warnings
Finished `dev` profile [unoptimized + debuginfo] target(s) in 1m 08s

vite build
✓ 2157 modules transformed.
✓ built in 450ms
```

`cargo fmt --all`、`cargo fmt --all -- --check`、`tsc --noEmit` 和 `git diff --check` 均通过。另在独立临时目录用 CLI 同时设置备份份数和浅色，确认保留注释与未知字段，再传入非法主题并比较文件内容，确认未变。

## 风险与未验证项

- `cargo test -q` 和 `cargo test -q --no-fail-fast` 退出码均为 1。后者共 180 项通过，3 项失败，均返回 `taskkill exit code: 1 ERROR: Access denied`。涉及 CLI「后台启动和停止同步到列表和详情」、MCP「启动读日志再停止」和 core「停止运行中的软件」。未修改这些用例和进程管理实现。
- 沙箱外运行测试和清理临时目录的审批请求未通过，工具返回 `approval request failed`，未提供进一步原因。附加验证时 Python 创建的两个临时目录在写入前就被拒绝访问，未能清理，分别为 `%TEMP%/tmpm48oomg_` 和 `target/tmpm6fq3dii`。之后用 PowerShell 在独立临时目录完成验证并清理。
- 按分工未运行 `cargo xtask gate`，未启动真机窗口。Windows 自动切换、Mica 实际观感、标题栏拖动与双击、窄窗和深浅色截图仍待主会话验证。自绘标题栏按设计不提供 Win11 贴靠布局浮层。

## 待确认术语 / 需要设计决策的问题

无。
