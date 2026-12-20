## 范围
- `apps/desktop/src/**`、`apps/desktop/src-tauri/**`（不改 Cargo.toml）、`crates/aineo-core/src/prefs.rs`、`crates/aineo-cli/src/**`、`crates/aineo-cli/tests/**`
- 不动依赖文件

## 步骤
- [ ] 1. 按场景清单写测试，跑一遍确认失败（红），把输出贴进 report.md（issue #006）
- [ ] 2. 一次做一个场景：theme 纯函数 → prefs.theme → CLI → pickSelected/状态文字 → 令牌化 style.css → main.tsx 主题切换 → 自绘标题栏 → 方案 B 布局
- [ ] 3. 全绿后整理代码（不改行为），删掉不再使用的视图模式代码和 i18n 键

## 验收
- [ ] 场景测试全部变绿，`cargo xtask gate` 通过（门禁由主会话跑）
- [ ] 主会话在真机上分别截浅色和深色两张图，对照 mockup.png 走查
