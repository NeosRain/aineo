# 架构决策记录（ADR）

代码里看不出原因的取舍记在这里。推翻旧决策时新写一篇，标「取代：ADR-NNNN」，旧的标「已被取代」。

| 编号 | 决策 | 状态 |
|---|---|---|
| [0001](0001-rust-single-exe.md) | 用 Rust，一个 exe；GUI 用 Tauri；工作流用 cargo xtask | 已接受 |
| [0002](0002-manifest-and-layout.md) | 清单用 TOML，有清单即登记；本体/配置/源码分开放 | 已接受 |
| [0003](0003-catalog-repo.md) | 在线目录是独立 git 仓库，投稿走 PR，不托管二进制 | 已接受 |
| [0004](0004-open-source-mit.md) | 开源，MIT | 已接受 |
