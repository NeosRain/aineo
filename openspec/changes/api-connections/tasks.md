## 范围
- `crates/aineo-core/src/**`、`crates/aineo-cli/src/**`、`crates/aineo-cli/tests/**`、`crates/aineo-mcp/**`
- `apps/desktop/src/ApiConnections.tsx`、`apps/desktop/src/AppApi.tsx`、`apps/desktop/src/model/api*.ts`、`apps/desktop/src/i18n.ts`、`apps/desktop/src-tauri/src/**`
- App.tsx、Detail.tsx 各只加一行挂载
- `docs/integration.md`、`integrations/**`
- 不动依赖文件
- 机密：绝不读取或打印本机真实凭据；测试不碰真实的凭据管理器

## 步骤
- [ ] 1. 按场景清单写测试，跑一遍确认失败（红），把输出贴进 report.md
- [ ] 2. 一次做一个场景：Secrets trait 和假实现 → connections.toml 读写 → resolve/env_for → 删除清理 → 检测 → launch 注入 → CLI → MCP → 桌面 → 文档
- [ ] 3. 全绿后整理代码（不改行为）

## 验收
- [ ] 场景测试全部变绿，`cargo xtask gate` 通过（门禁由主会话跑）
- [ ] 主会话在真机上用一个假 key 走一遍：添加、检测、凭据管理器里能看到 `aineo` 条目、删除后条目消失
