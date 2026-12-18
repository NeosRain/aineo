# AI 工作流（唯一入口）

主线是 `main`，就在仓库根目录。所有改动走同一条路：

```
拷问(grill) → 样图(mockup，界面才要) → 规格(spec) → 派单(dispatch) → 门禁 → 审查(review) → 合入(land) → 日志
```

## 分工

| 角色 | 负责 |
|---|---|
| 用户 | 提想法、报问题（截图 + 一句话）；拍板取舍、发版、建远端仓库 |
| Claude | 拷问需求、写规格、加依赖、派单、审查、合入、最终验收 |
| Codex | 按规格写测试和实现，交付 report.md |

## 授权

- 门禁通过 + Claude 审查通过 → 自动合入 main（有远端时自动推送）。
- 发版、发布到外部（GitHub Release、在线目录、网站）要用户点头。

## 一个改动的完整步骤

1. **拷问**：把需求问成「场景清单」，用户确认。
2. **写规格**：`openspec/changes/<ID>/proposal.md` + `tasks.md`（格式见 `openspec/project.md`）。新依赖由我加进 `Cargo.toml`。提交到 main。
3. **派单**：`cargo xtask dispatch <ID> [--effort high]`，立即返回运行目录 `work/ai-runs/<ID>/<时间>/`。
4. **等结果**：`cargo xtask status` 看到 `finished exit=N`；报告在运行目录 `last-message.md`，变更目录里有 `report.md`。
5. **审查**：按 `ai/prompts/review.md`。小问题我直接改；大问题写进 tasks.md 末尾「## 审查意见」，`cargo xtask dispatch <ID> --resume`。
6. **合入**：`cargo xtask land <ID> -m "feat(core): 中文说明"`：提交工作树 → 合最新 main → 门禁 → 合入 → 归档规格 → 删工作树 → 推送。规格里的「决策 / 术语」由我手动并入 `docs/adr`、`docs/glossary.md`。
7. **收工**：日志、CURRENT、BUGS（见 AGENTS.md）。

## 常用命令

| 想做什么 | 命令 |
|---|---|
| 门禁 | `cargo xtask gate` |
| 开工作树 | `cargo xtask worktree <ID>` |
| 派 Codex | `cargo xtask dispatch <ID> [--effort low|medium|high] [--model M]` |
| 打回续派（续接原会话） | `cargo xtask dispatch <ID> --resume` |
| 看进度 | `cargo xtask status [ID]` |
| 合入 | `cargo xtask land <ID> -m "<说明>" [--keep-spec] [--no-push]` |

## 已知限制

- 派单只支持 Windows 上的 Codex 桌面版：在它的包上下文里启动无窗口的 `codex-runner.exe`（SSH 里直接跑没有包身份）。
- Codex 沙箱不能联网：派单前自动 `cargo fetch`；新依赖必须写在规格里、由主会话预先加好。
- 还没接：Codex 额度用完转 DeepSeek、Aiotto 换号续跑、并发名额限制。需要时从瓶盖校区 `scripts/ai/codex.py` 移植。
- 不要用 `git stash`：所有工作树共用一份 stash 列表。
