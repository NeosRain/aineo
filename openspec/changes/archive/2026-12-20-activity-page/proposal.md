# activity-page：做出「Agent 动态」页和详情里的 Agent 分组（现在是「即将推出」占位）；CLI 输出整理

用户已批准，直接开工。fix-toggle-elevation 的「先查后做」做得很干净，这单是把已有的动态记录真正展示出来。

## 背景（已核实的事实）
- `crates/aineo-core/src/activity.rs` 已经把写操作逐行记进 `<根目录>/activity.jsonl`，字段为 `{time, actor, action, app, ok, detail}`，`recent(home, limit)` 返回最近 N 条。
- 记录有三处不足：
  - MCP 的 actor 是客户端名，桌面和 CLI 都是 `"aineo"`，分不出是谁做的；
  - 失败的记录只有 `ok=false`，没有失败原因。用户真机上切开关失败两次，动态里只有 `detail:"enabled"`；
  - 文件只追加、不清理。
- 桌面 `App.tsx` 的 agent 页、`Detail.tsx` 的「Agent」分组目前都只显示 `t("soon")`。
- CLI `aineo info` 把参数打印成 Rust Debug 格式，比如 `参数：[]`。

## 要做
1. **core activity**：
   - Record 增加 `error: Option<String>`，失败时写入错误文本，最长 300 字符，超出截断加「…」。旧行没有这个字段也能读。错误文本经过 `crate::oem::decode` 之后才写入；api 模块的错误本来就不含 key，这里不另做处理。
   - actor 约定：桌面为「界面」，托盘为「托盘」，CLI 为「命令行」，MCP 沿用客户端名。各入口用现有的 `with_actor` 标注。
   - 新增 `query(home, Filter{ app: Option<String>, source: All|Agent|Me, failed_only: bool, limit, before: Option<(u64, usize)> }) -> Page{records, next}`，用于分页。Agent 指 MCP 客户端，Me 指界面、托盘、命令行。
   - 容量控制：`append` 前如果文件超过 1 MiB，保留最后 5000 行，经临时文件原子替换。
2. **桌面「Agent 动态」页**：
   - 时间线最新的在上，按天分组（今天、昨天、日期）。
   - 每条显示时间、来源（Agent 显示客户端名并带机器人图标，界面、托盘、命令行显示人形图标）、操作的中文名、软件名、结果。软件名可点击，跳到「我的软件」并选中该软件。失败的条目标红并显示原因。
   - 操作中文名放在 `src/model/activity.ts` 的映射里，未知的原样显示。比如 set_toggle 是「切换开关」，set_setting 是「修改设置」，run_action 是「执行操作」，launch 和 stop 是「启动 / 停止」，write_config 是「改配置原文」，restore_backup 是「还原备份」，migrate_app 是「迁移」，install、update、uninstall 是「安装 / 更新 / 卸载」，set_app_connection 是「指定 API 连接」。
   - 顶部有筛选：来源（全部 / Agent / 我自己）、软件下拉、「只看失败」。
   - 底部「加载更多」，用 next 游标取下一页。
   - 页面可见时每 5 秒刷新一次第一页。
3. **详情的 Agent 分组**：显示这个软件最近 5 条动态，同样的行样式，再加一个「查看全部」，跳到动态页并带上软件筛选。
4. **CLI**：
   - `aineo activity [--app <id>] [--agent|--me] [--failed] [--limit N] [--json]`，每行格式为「时间 来源 操作 软件 结果」。
   - `aineo info` 改成人看的格式：空参数不显示，参数用空格连接（含空格的加引号）。
5. **MCP**：现有的动态工具支持 app、source、failed_only 参数，返回里带上 error。

## 不做
- 发现页和在线目录；动态推送（用轮询）；撤销操作。

## 场景清单
- 场景 1：失败的操作记下 error，长错误截断到 300 字符加「…」；旧格式的行（没有 error）也能读 → `aineo_core::activity::tests::失败记录原因`
- 场景 2：按软件、来源（Agent / 我自己）、只看失败筛选；分页游标连续翻页不重复、不漏 → `aineo_core::activity::tests::筛选与分页`
- 场景 3：文件超过 1 MiB 后再追加，只保留最后 5000 行，最新一条在里面 → `aineo_core::activity::tests::超限裁剪`
- 场景 4：CLI 的 actor 是「命令行」；`aineo activity --failed` 只列失败的 → `tests/cli.rs::动态命令筛选`
- 场景 5：`aineo info` 空参数不显示「参数」行，有参数时用空格连接，含空格的加引号 → `tests/cli.rs::信息输出可读`
- 场景 6：按天分组（今天、昨天、日期）和操作中文名映射，未知的原样显示 → `src/model/activity.test.ts`

## 决策
- 动态裁剪到 5000 行：项目会持续用一年以上，文件不能无限增长；5000 条足够回看。

## 术语
| 术语 | 含义 | 代码里叫 | 别名/不要说 |
|---|---|---|---|
| 动态 | 对软件的每次写操作记录（谁、何时、做了什么、成没成） | `activity` | 日志（日志专指软件自己的输出） |
| 来源 | 动态由谁发起：Agent（MCP 客户端）或我自己（界面、托盘、命令行） | `actor` / `source` | |
