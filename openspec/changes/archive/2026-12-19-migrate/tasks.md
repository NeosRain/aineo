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

## 设计回答（主会话，2026-12-19）
- 问：是否将经迁移记录验证的原目录复制还原加入提权白名单？
- 答：**加**。还原时若原目录写入需要管理员（如 Program Files），把「从 aineo 副本复制回迁移记录里的 `from` 路径」作为白名单步骤，与该次还原的其它管理员步骤（重建最高权限计划任务、regsvr32、公共快捷方式）合并成一次提权；目标路径必须严格等于迁移记录的 `from`，源必须是该软件的 aineo 副本，否则拒绝。补一条测试：`aineo_core::migrate::tests::还原到需管理员的原目录合并为一次提权`。
