## 范围
- `crates/aineo-core/src/**`、`crates/aineo-cli/src/**`、`crates/aineo-cli/tests/**`、`crates/aineo-mcp/src/**`（工具描述同步）
- `apps/desktop/src/**`、`apps/desktop/src-tauri/src/**`、`docs/integration.md`、`docs/manifest.md`（autostart 新写法与风险说明）
- 不动依赖文件
- 测试不得改真实计划任务和注册表

## 步骤
- [ ] 1. 按场景清单写测试，跑一遍确认失败（红），把输出贴进 report.md（issue #007、#008）
- [ ] 2. 一次做一个场景：oem 解码 → 先查后做 → 中途回退 → 接管 → autostart 子命令 → 还原 → CLI → 桌面
- [ ] 3. 全绿后整理代码（不改行为）

## 验收
- [ ] 场景测试全部变绿，`cargo xtask gate` 通过（门禁由主会话跑）
- [ ] 真机：主会话复现报错是正常中文；接管那一步由用户本人点 UAC
