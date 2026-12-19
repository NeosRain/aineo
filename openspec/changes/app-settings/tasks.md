## 范围
- `crates/aineo-core/src/**`、`crates/aineo-cli/src/**`、`crates/aineo-cli/tests/**`、`crates/aineo-mcp/src/**`
- `docs/integration.md`（新建）、`docs/manifest.md`、`integrations/**`（新建）
- 不动 Cargo.toml / Cargo.lock（依赖已加好）、不动 `apps/desktop/**`

## 步骤
- [ ] 1. 按场景清单写测试，跑一遍确认失败（红），输出贴进 report.md
- [ ] 2. 一次一个场景写最少实现变绿：manifest 新段 → prefs/backup → settings → toggle（先定 trait 与假实现） → action → scaffold/guide → CLI → MCP
- [ ] 3. 写 docs/integration.md、integrations/prompt.md、integrations/skills/aineo-integrate/SKILL.md，更新 docs/manifest.md
- [ ] 4. 全绿后整理（不改行为）

## 验收
- [ ] 场景清单的测试全部变绿 + `cargo xtask gate` 通过（门禁由主会话跑）
- [ ] 真实系统实现（schtasks/reg/taskkill）不在测试里调用；主会话在真机用双击隐藏冒烟
