# 审查清单

1. 读运行目录 `status.txt`（exit）、`last-message.md`，变更目录 `report.md`。
2. `cd work/ch-<ID> && git status --short && git diff --stat main`，新文件也要看。
3. **先看测试**：场景清单每条都有对应测试、名字对得上？有先红后绿的输出？同义反复、mock 内部、断言调用次数 → 打回。改了旧测试期望值 → 规格里必须写明。
4. **再看实现**：越范围？偷加依赖？造轮子？吞异常 / `unwrap` 在非测试代码里乱用？补丁味（超时 / 重试 / 特判 if 没解决根因）？
5. **红线**：路径越界检查、sha256 校验、未经同意执行下载的东西、凭据写进仓库。
6. 自己跑 `cargo xtask gate`（在工作树里）。
7. 通过 → `cargo xtask land`；不通过 → tasks.md 末尾写「## 审查意见」→ `cargo xtask dispatch <ID> --resume`。
