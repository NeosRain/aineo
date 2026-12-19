## 范围
- `crates/aineo-core/src/**`、`crates/aineo-cli/src/**`、`crates/aineo-cli/tests/**`、`crates/aineo-mcp/src/**`
- `apps/desktop/src/**`、`apps/desktop/src-tauri/src/**`、`docs/integration.md`（加 `[[com]]`、`migrate` 字段说明）
- 不动依赖文件

## 步骤
- [ ] 1. 按场景清单写测试，跑一遍确认失败（红），输出贴进 report.md
- [ ] 2. 先定 Host trait 与假实现，再一次一个场景变绿：plan → 复制与清单 → 回滚 → 快捷方式 → 计划任务 → com → 提权合并 → 还原 → teardown → CLI/MCP → 桌面
- [ ] 3. 全绿后整理（不改行为）

## 验收
- [ ] 场景测试全部变绿 + `cargo xtask gate` 通过（门禁由主会话跑）
- [ ] 真实系统实现不在测试里调用；主会话在真机用双击隐藏（需一次 UAC，用户本人点）验收
