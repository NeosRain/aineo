## 范围
- `apps/desktop/src-tauri/src/**`、`apps/desktop/src-tauri/capabilities/**`（如需要）
- 不动依赖文件

## 步骤
- [ ] 1. 写场景测试，跑一遍确认失败（红），把输出贴进 report.md
- [ ] 2. 实现，测试变绿
- [ ] 3. 整理代码

## 验收
- [ ] 测试变绿，`cargo xtask gate` 通过；主会话在真机上连开两次，确认只有一个进程
