## 范围
- `crates/aineo-core/src/**`、`crates/aineo-cli/**`（不改 Cargo.toml）、`crates/aineo-mcp/src/**`、`apps/desktop/src/**`、`apps/desktop/src-tauri/src/**`、`apps/desktop/src-tauri/capabilities/**`、`apps/desktop/src-tauri/tauri.conf.json`
- `docs/integration.md`、`integrations/**`
- 不动依赖文件

## 步骤
- [ ] 1. 按场景清单写测试，跑一遍确认失败（红），把输出贴进 report.md
- [ ] 2. 一次做一个场景：menu 模型 → 注入 AINEO_TRAY → fold 和假 Host → 偏好 → CLI/MCP → 桌面托盘 → 设置页与详情 → 文档
- [ ] 3. 全绿后整理代码（不改行为）

## 验收
- [ ] 场景测试全部变绿，`cargo xtask gate` 通过（门禁由主会话跑）
- [ ] 主会话在真机上截托盘菜单的图，检查双击隐藏的开关能从托盘切换（只有用户批准后才真的切换）
