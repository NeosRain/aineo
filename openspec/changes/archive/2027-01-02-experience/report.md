# experience · 验证

桌面、CLI 与 MCP 使用同一根目录。经验写入持有看板锁，按草稿、原件、图片内容去重。原件状态在详情和导出时核对。

## 红绿回归

```text
cargo test --locked -p neoflow-cli --test mcp 列出全部工具
exit 101   left: 40   right: 44
pnpm --dir apps/desktop test -- ProjectHub.test.tsx
exit 1     1 failed | 5 passed (6)
cargo test --locked -p neoflow-core --test experience 长句
exit 101   长句仅零星重合时不推荐且支持按符号定位 ... FAILED
cargo test --locked -p neoflow-cli --test mcp 两个项目
exit 101   assertion failed: matches[0].get("history").is_none()

neoflow dev gate
exit 0     GATE PASSED
Tests  115 passed (115)
test result: ok. 7 passed; 0 failed   (experience)
test result: ok. 18 passed; 0 failed  (mcp)
QQ 桥隔离联调 80 passed
work/gates/20270102T195613-ai-experience/receipt.json
```

首次门禁时外部工具试验占用了 debug 可执行文件，Windows 拒绝替换。将试验放进独立发布目录后重跑。发布构建退出 0，复制后 SHA256 核对通过。无窗口浏览器以模拟 IPC 验证导航、检索、认可、反馈、另存与新增。

## 试验与边界

- 两个项目各取两处本机源码，包含两处工作区版本。8 条改写需求，原推荐逻辑只给名称时命中 0，加入摘要与人工关键词后首位命中 8。4 条反例中初轮误荐 1 条，调整字对覆盖要求后同题复测为 0。样本参与调参，真实开发采用率待测。
- Agent History 限定两份合成记录，按项目查到两个来源。OpenViking 0.6.0 使用真实 CLI 和本机回环模拟服务，验证查询、URI 和命令回显后的 JSON 解析。模型效果待测，默认使用本机检索。
- Git 追溯由临时仓库验证 Entire 标记、源文件过滤与提交缺失。安卓双图使用样本 PNG 回读，设备切换沿用工作台的基准绑定。真机操作及两个真实 Agent 自主交接待验。
