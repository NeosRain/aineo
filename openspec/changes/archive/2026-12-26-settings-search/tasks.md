## 范围
- `apps/desktop/src/model/search.ts`、`apps/desktop/src/model/search.test.ts`
- `apps/desktop/src/model/apps.ts`、`apps/desktop/src/model/apps.test.ts`（`filterApps` 分词）
- `apps/desktop/src/model/settings.ts`、`apps/desktop/src/model/settings.test.ts`
- `apps/desktop/src/SearchResults.tsx`、`apps/desktop/src/SearchResults.test.tsx`
- `apps/desktop/src/SoftwareSettings.tsx`，以及从中抽出的共用文件（`apps/desktop/src/` 下，不超过两个）
- `apps/desktop/src/App.tsx`、`apps/desktop/src/Detail.tsx`（仅 `Action` 类型）、`apps/desktop/src/i18n.ts`、`apps/desktop/src/style.css`
- `openspec/changes/settings-search/report.md`
## 步骤
- [ ] 1. 按场景清单写测试（中文名，首行 `// 场景：…`），跑一遍确认失败（红），输出贴进 report.md
- [ ] 2. 先抽出共用的行和写入逻辑，确认现有测试仍绿
- [ ] 3. 一次一个场景写最少实现变绿
- [ ] 4. 全绿后整理（不改行为），`npm test` 和 `npx tsc --noEmit` 的输出贴进 report.md
## 验收
- [ ] 场景清单的测试全部变绿 + `cargo xtask gate` 通过（门禁由主会话跑）
