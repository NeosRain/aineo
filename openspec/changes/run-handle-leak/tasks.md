## 范围
- `crates/aineo-handles/src/lib.rs`
- `crates/aineo-cli/src/main.rs`（只在 `main()` 开头加调用）
- `crates/aineo-cli/tests/cli.rs`、`crates/aineo-cli/tests/mcp.rs`
- `openspec/changes/run-handle-leak/report.md`
## 步骤
- [ ] 1. 按场景清单写测试（中文名，首行 `// 场景：…（issue #015）`），跑一遍。场景 1、2、3、5 必须先红，输出贴进 report.md；场景 4 现在就是绿的，用来防止改坏
- [ ] 2. 实现清理函数，场景 5 变绿；再在 `main()` 里调用，场景 1、2、3 变绿
- [ ] 3. 简化旧测试里绕开此问题的写法；全绿后整理（不改行为）
## 注意
- 测试用的软件设为 20 秒后自己退出，断言 8 秒内返回；测试结尾停掉它，不留进程。
- 场景 2 用 `CommandExt::raw_arg` 拼 cmd 的命令，用 `findstr` 按软件 ID 过滤，避开中文编码。
- 场景 5 需要一个可继承的管道：用 `std::io::pipe()` 创建，再在测试里设上可继承标记。
- 另一单 `settings-search` 正在改 `apps/desktop/src`，本单不碰。
## 验收
- [ ] 场景清单的测试全部变绿 + `cargo xtask gate` 通过（门禁由主会话跑）
