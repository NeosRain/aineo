## 范围
- `apps/desktop/src/**`、`apps/desktop/src-tauri/src/**`
- 不动 `crates/**`、依赖文件

## 步骤
- [ ] 1. 按场景清单写测试，跑一遍确认失败（红），输出贴进 report.md
- [ ] 2. Tauri 命令 → model/settings.ts → 详情区块 → 偏好页，一次一个场景变绿
- [ ] 3. 全绿后整理（不改行为）

## 验收
- [ ] 场景测试全部变绿 + `cargo xtask gate` 通过（门禁由主会话跑）
