# 经验库图形入口

左侧导航可进入功能经验库，项目详情和元工具中心指向同一页。通过已有检索接口取得完整列表，以来源项目和文件相对路径筛选对照记录。可选择目标，复制评估指令或登记复用结论。

## 验证

```text
pnpm --dir apps/desktop test -- ProjectHub.test.tsx
exit 1   Tests 1 failed | 6 passed (7)
expect(html).toContain("功能经验库")

neoflow dev gate
exit 0   Tests 116 passed (116)
GATE PASSED
work/gates/20270102T202226-ai-experience-ui/receipt.json
```

无窗口 Edge 加载编译后的桌面前端。真实 CLI 长句只命中一条，使用本机记录与模拟 IPC 验证从侧栏展开第二条、切换后目标仍选中、复制任务含目标编号、认可、反馈、另存、新建。剪贴板和写入均在浏览器样例内验证。
