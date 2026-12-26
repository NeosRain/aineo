# tray-unlock 任务

1. 按场景清单写或改测试，先跑一遍确认失败，失败输出贴进 `report.md`。
2. 改 `aineo-core` 的托盘模型，让场景 1–3 变绿。
3. 改桌面端 `tray.rs`，删掉适配检查和不再需要的分支，确认 `cargo clippy -p aineo-desktop --all-targets` 通过。
4. 改 `docs/integration.md` 和工具说明。
5. 全绿后整理代码，不改行为；绿的输出贴进 `report.md`。
