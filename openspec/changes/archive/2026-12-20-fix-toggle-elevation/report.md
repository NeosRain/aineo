# report：fix-toggle-elevation

Codex 实现到收尾阶段时额度耗尽（codex.log：Your workspace is out of credits），未写报告。以下由主会话补记。

- 红：Codex 的红输出未留存（会话中断）。
- 绿：主会话在工作树跑 `cargo xtask gate` 通过（回执 work/gates/20261220T111307-ai-fix-toggle-elevation）。核对场景清单的 8 个测试名都存在：oem.rs、toggle.rs（4 个）、migrate/tests.rs、tests/cli.rs、model/settings.test.ts。
- 真实权限判断：`can_change_task` 用 Get-ScheduledTask 的 RunLevel，加上当前令牌是否属于 Administrators 来判断（未提权的 UAC 令牌返回 false）。
