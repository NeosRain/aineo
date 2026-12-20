## 范围
- `crates/aineo-core/src/**`、`crates/aineo-cli/**`（不改 Cargo.toml）、`crates/aineo-mcp/**`
- `apps/desktop/src/**`、`apps/desktop/src-tauri/src/**`
- `docs/catalog.md`（新建）、`docs/manifest.md`（catalog 字段）
- 不动依赖文件；测试不访问真实网络

## 步骤
- [ ] 1. 按场景清单写测试，跑一遍确认失败（红），把输出贴进 report.md，没有红的输出审查直接打回
- [ ] 2. 一次做一个场景：build/check → fetch 缓存 → 清单校验 → 安装合并 → list → 偏好 → CLI/MCP → 发现页
- [ ] 3. 全绿后整理代码（不改行为）

## 验收
- [ ] 场景测试全部变绿，`cargo xtask gate` 通过（门禁由主会话跑）
- [ ] 主会话建本地目录仓库，用 `aineo catalog build` 生成索引；远端仓库建好后，在真机上从「发现」页装一个软件
