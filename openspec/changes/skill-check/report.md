# 项目技能检查

### 红

cargo test -q -p neoflow-core --test project_hub 补齐 退出 1，cannot find function check_skills / fill_skills。

### 绿

- 项目核心 15 项通过。neoflow dev gate 退出 0，GATE PASSED，前端 113 项、QQ 隔离 80 项。回执 work/gates/20270102T093351-ai-skill-check/receipt.json。
- 生产界面与隔离 CLI 验收两次，repaired 7 -> 8, original matched。检查缺失 CLI 和已移动目录，PASS missing CLI warned, moved directory refused。保留手改、旧修订号拒绝和外部目录保护见核心测试。
- 隔离 Codex app-server skills/list 输出 loaded 15 missing [] errors 0，包含补齐的平板技能。Claude 入口文件一致。未验证 Claude 客户端识别或模型实际调用。
- release 构建退出 0，试用版校验通过。
