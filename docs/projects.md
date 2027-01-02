# 项目、资源与设备

## 第一次打开

首页选一个项目。卡片显示最近的上报或本地提交，右边列出当前步骤和能复用的资源。

- 想知道做到哪了，点「复制查进度指令」。在该工程的 AI 会话里粘贴发送，AI 会按指令核对现状、阻塞和下一步。
- 想推进工作，在「这次想做什么？」填一句话，例如“修复同一天重复提醒”。点「开始并复制任务」，回到项目会话粘贴发送。NeoFlow 同时保存目标和排期，已有的独立验收条件会保留。
- 指令含本机目录、项目编号和进度上报命令。发送前可点「预览」。能使用本机 CLI 的 AI 按指令上报后，回首页看结果。核对通过再去「项目详情」点「完成这一步」。

首页优先列出本轮项目，最多展示六项，其他项目可从「全部项目」进入。打开首页时读取本地 Git 最近一次提交，页面可见时每分钟更新。提交日期和说明仅供查看，步骤由使用者确认。

## 功能经验库

点左侧「功能经验库」，按效果、符号或相对路径搜索。「元工具中心」也能打开该页。项目详情的「功能经验」会筛选来源与复用项目，并预选当前项目为交接目标。跨项目找实现时切到「全部项目」。首页复制开发任务和 `neoflow project brief p1` 都会提示 Agent 先查经验。

展开「对照同一源码的其他记录」，可按项目和文件找到搜索遗漏的记录，并排核对不同 Agent 的摘要、取舍和验证。点「查看对照记录」切换原件。选好目标项目后，点「复制给 Agent」，把评估任务粘贴到该项目会话。实际采用或放弃后在下方记录理由。

「收录功能」选择来源项目，填写用途和限制。可以先存草稿，补齐源码后另存版本。源码采用仓库相对路径，详情核对文件摘要和本地提交。工作区版本可能包含未提交修改。测试命令与结果写入验证栏，视觉认可在桌面单独操作。安卓工作台选择项目、固定改前画面、对比当前，再点「保存为可复用功能」带入双图和基准批注。

让两个 Agent 使用同一个 NeoFlow 根目录。MCP 的 `search_experience` 返回前三条摘要，`get_experience` 核查原件，`save_experience` 由客户端提交草稿，`record_reuse` 记录目标项目采用情况和理由。只填写实际使用过的 Skill、库与验证结果。历史栏可填会话编号。经验和截图保存在根目录的 experience.json 和 experience-*.png。

以下 PowerShell 示例使用已登记的 p1、p2。先检查检索结果，再按实际情况填写结论。

```powershell
neoflow project experience save '{"project":"p1","title":"玻璃顶栏","summary":"滚动时透出模糊背景","keywords":"半透明 毛玻璃","exclude":"物理"}'
$items = neoflow project experience search "毛玻璃" | ConvertFrom-Json
$id = $items[0].id
neoflow project experience get $id
neoflow project experience trace $id
neoflow project experience reuse $id p2 "当前设备性能不满足要求" --declined
```

### 外部工具

- Git 追溯按文件查看最近 12 项提交及已有 Entire-Checkpoint 标记。经授权需要查本机历史时，安装 [Agent History](https://github.com/Monishkumarvr/agent-history-mcp) 后显式调用 `neoflow project experience history p1 "顶栏"`。查询结果由调用方阅读，经验库只保存手动填写的线索。
- [OpenViking](https://docs.openviking.ai/en/getting-started/quickstart) 用于可选对照。先配置服务、模型与 ov 客户端，首次运行按提示设置语言。用 `$dir = neoflow project experience export | ConvertFrom-Json` 生成独立快照，含已认可且原件一致的标题、摘要、检索词、排除词和编号。核对内容和目标服务后用 `ov add-resource $dir --to viking://resources/neoflow --wait` 导入，再用 `neoflow project experience viking "毛玻璃"` 查询。快照和外部索引各自维护，本地变更后需重新核对索引。

## Git 总览

点「我的项目 → Git」。未归档项目按冲突、未提交、未推送和落后优先排列。点「未提交」筛出待处理的工作区，展开查看文件名与状态。一个文件既暂存又继续修改时计一项。未跟踪目录按一项计，最多展示前 150 项。点项目名进入详情。

「未推送」按当前分支相对本机上游记录领先的提交数判断。只有本地分支时看「无上游」。远端更新需先在 Git 中获取，再点「刷新 Git」。页面可见时每分钟读一次。检查范围是登记的工作目录及当前分支，其他工作树需单独登记。命令行用 `neoflow project git` 或 `neoflow project git p2`。

## 新建项目自动复用

在「我的项目 → 添加项目」填写目标，例如“安卓日程，适配平板分屏和折叠屏，复用液态玻璃”。桌面根据项目名、目标和所选流程的关键词预选元工具。已有登记排在发现项前面，安卓项目默认只选一个模拟器，名称含“专用”的资源由你手选。取消勾选可排除单项，关闭「自动复用」保留手选和模板项。选择「内置 · 多端适配」可套用验收流程。

「元工具中心 → 多端适配」提供 13 个内置 Skill，点开可读指引和参考来源。另有通用开工 Skill。新项目在 `.agents/skills` 和 `.claude/skills` 下生成两套同名入口。内置技能包含离线正文。本机技能通过 `neoflow project brief 项目编号` 查找原件，命令和桌面需要共用根目录。既有目录只登记关联，后续编辑会更新 brief，创建后可在项目详情补齐缺失入口。

打开元工具中心或建项表单自动发现。可点「重新扫描」。检查 NeoFlow 根目录下的 skills、components 和 android-avd，用户目录的 .agents、.codex、.claude 下的 skills，配置的 Codex 和 Claude 目录、Android SDK、AVD 目录以及 PATH 中的常用工具。共享组件在 components 下每个子目录对应一项。扫描不运行工具。选中后保存项目或模板才登记，移除登记后原件仍可再次发现。

命令行可先运行 `neoflow project discover` 获取候选，合并 `neoflow project list` 的已登记项，将所需编号放进 create 的 resources。命令行按提交的列表创建。

## 检查项目 Skill

打开「我的项目 → 项目详情 → 共用资源 → 检查 Skill」。表格分别显示原件和 Codex、Claude 两个入口的文件状态。若命令行与桌面指向不同的 NeoFlow 根目录，先在当前根目录使用配套 CLI 核对项目。项目移动后应先核对登记路径。

「补齐缺失入口」只处理当前项目直接关联且原件可用的 Skill。适用于 NeoFlow 在本机 projects 下创建且仍保留两份开工指引的项目。已改动的入口由用户维护。登记已有项目只检查。解除关联后自行核对项目中留下的文件。

命令行用 `neoflow project skills p2` 检查。需要补齐时，用 `neoflow project list` 查当前 revision，执行 `neoflow project skills p2 --fill --revision 3`，替换示例编号与修订号。文件检查不调用模型。

## 从已有项目开始

1. 打开「元工具中心 → 登记资源」。Skill 可拖入含 SKILL.md 的目录。组件和环境选本机文件或目录，软件从「我的软件」选择，设备填已有的 AVD 名称或设备序列号。
2. 打开「我的项目 → 添加项目」。选择「登记已有目录」可拖入现有工程。填写名称和目标，选择资源，展开「调整工作流」修改步骤或另存模板。新项目在 NeoFlow 根目录的 projects 下创建目录及 AGENTS.md、CLAUDE.md，脚手架和组件接入由实际开发者完成。
3. 点开项目，切换到「本轮推进」。卡片显示已完成步骤和最新脚本状态。「编辑项目」可记阻塞、完成条件和下次再做的内容。交接对象是一条记录。消息中心沿用独立的会话绑定和投递方式。
4. 「关系画板」可以点项目看引用，也可以点资源看使用方。合并保留来源记录及两个目录，撤销合并可恢复。移除只清理归档登记。关联资源由多个项目和模板共用，解除引用后才可移出元工具中心。

## 让 Agent 接手

所有入口应使用同一根目录。项目 ID 从详情中的「工作流与交接」或以下命令查看。既有项目的指引由使用者自行维护，可以直接把查询指令交给 Agent。

```powershell
neoflow project list
neoflow project brief p2
neoflow message report --project "示例" --job build-01 --seq 1 running "正在构建"
```

脚本按项目名称精确匹配，桌面每三秒读取消息中心最近一百条进度。指引中的资源路径仅供本机使用。项目步骤和脚本结果分别记录，完成步骤由使用者确认。

## 共用设备

```powershell
neoflow project borrow p2 r1 session-a
neoflow project release q3 session-a
```

示例中的项目、资源和票据 ID 要换成实际返回值。每个会话使用独有的 owner。重复申请可查位置。只有 position 等于 0 时才可使用 target 指向的设备。使用方负责连接、验证、清理本次测试数据和归还。等待时可凭票取消。会话中断时先确认相关进程已经结束，再在「元工具中心 → 设备队列」归还。每个根目录有一个共用名额，其他程序需要接入这套借还流程才能参与排队。

主 MCP 提供 list_projects、borrow_device、release_device。CLI 也可用 `neoflow project edit` 提交单个 JSON 操作。用 `--revision` 指定读取时的版本可防止覆盖其他窗口的更新。

```powershell
neoflow project edit '{"action":"note","text":"补充平板验收"}'
```

看板、模板和队列保存在根目录 projects.json。工作流模板保存步骤和资源引用，套用后可独立调整。
