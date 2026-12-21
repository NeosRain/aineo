# yaml-config 交付报告

## 状态

实现完成。11 个指定场景与 2 个补充场景通过。工作区全量验证结果见下文。

## 改动文件

- `crates/aineo-core/src/manifest.rs` 支持显式 `yaml`、两种后缀推断和错误格式校验。
- `crates/aineo-core/src/settings/document.rs` 将 YAML 接入统一的解析、读取和编辑接口。
- `crates/aineo-core/src/settings/yaml.rs` 按事件建立节点索引，定位并替换原文标量，写前重新解析核对。
- `crates/aineo-core/src/settings.rs` 引入 YAML 模块，通过公开接口测试读写、拒绝写入和还原。
- `crates/aineo-core/src/profile/tests.rs` 验证多个 YAML 设置项及配置型开关的导出和套用。
- `crates/aineo-core/src/registry.rs` 改用 winsplit 拆分登记和安装共用的入口。
- `crates/aineo-core/src/registry/tests.rs` 增加 #010 的核心库回归测试。该文件在范围外，因指定的 `registry::tests` 位于此处，只补测试。
- `crates/aineo-cli/tests/cli.rs` 从 CLI 登记后重读清单，验证 #010。
- `crates/aineo-core/Cargo.toml` 移除 shell-words。
- `Cargo.lock` 移除 shell-words 的依赖引用及包记录。
- `docs/manifest.md` 补充配置文件格式、YAML 示例及 Windows 入口写法。
- `docs/integration.md` 更新格式与键路径约定，`aineo guide` 通过已有的 `include_str!` 同步。
- `openspec/changes/yaml-config/report.md` 保存本次交付证据。

## 关键决定与理由

- 保留带 BOM 的完整原文。saphyr-parser 的位置按字符计，替换前换算为 UTF-8 字节位置。空值用零宽插入，带引号的标量剔除行尾注释，块标量保留后续换行和缩进。路径或读回值不符时，在备份和落盘前返回错误。
- 沿用原有的写锁、原子替换、备份还原和配置方案流程。只拒绝涉及锚点或别名的目标，文件其他位置的锚点不影响正常修改。
- 现有测试要求单引号包住的程序和参数继续可用，也要求拒绝空程序、未闭合引号。在不含双引号的入口中兼容原有单引号边界，路径内部的撇号保留。winsplit 会接受未闭合的引号，因此用末尾独立参数检查引号是否闭合。
- 按派单分工保留 #010 的 issue 和 `docs/BUGS.md` 给主会话处理。未改版本号，未提交或推送。

## 测试

新增清单推断、标量读取、逐字节编辑、字符串引号、下拉项、结构拒写、备份还原、原文校验、配置方案、核心库和 CLI 入口共 11 个指定场景。另测带引号的值后有注释、空值与块标量的相邻内容。文件测试使用自动清理的临时目录。

### 红

首次执行的输出节选，省略临时目录和编译日志。两条命令退出码均为 1。

```text
cargo test -p aineo-core --lib -- yaml 入口保留反斜杠
running 10 tests
test manifest::tests::按扩展名推断yaml ... FAILED
test profile::tests::yaml方案套用 ... FAILED
test settings::tests::读取yaml各类标量 ... FAILED
test settings::tests::yaml原文写入校验 ... FAILED
test registry::tests::入口保留反斜杠 ... FAILED
test settings::tests::yaml字符串必要时加引号 ... FAILED
test settings::tests::yaml下拉项 ... FAILED
test settings::tests::改yaml只动目标值 ... FAILED
test settings::tests::yaml结构不符拒绝写入 ... FAILED
test settings::tests::yaml写入有备份 ... FAILED

called `Result::unwrap()` on an `Err` value: "配置文件「data」的路径或格式无效"
  left: "binsnow_shot.exe"
 right: "bin\\snow_shot.exe"
test result: FAILED. 0 passed; 10 failed; 0 ignored; 0 measured; 196 filtered out; finished in 0.02s

cargo test -p aineo-cli --test cli 命令行登记保留入口反斜杠
test 命令行登记保留入口反斜杠 ... FAILED
  left: String("binx.exe")
 right: "bin\\x.exe"
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 29 filtered out; finished in 0.13s
```

### 绿

以下为实现后定向测试的实际输出，退出码均为 0。

```text
cargo test -p aineo-core --lib -- yaml 入口保留反斜杠
running 12 tests
test manifest::tests::按扩展名推断yaml ... ok
test settings::tests::读取yaml各类标量 ... ok
test registry::tests::入口保留反斜杠 ... ok
test settings::tests::yaml结构不符拒绝写入 ... ok
test settings::tests::yaml原文写入校验 ... ok
test settings::tests::yaml引号后注释不变 ... ok
test settings::tests::改yaml只动目标值 ... ok
test settings::tests::yaml下拉项 ... ok
test profile::tests::yaml方案套用 ... ok
test settings::tests::yaml写入有备份 ... ok
test settings::tests::yaml空值和多行标量保留相邻内容 ... ok
test settings::tests::yaml字符串必要时加引号 ... ok

test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 196 filtered out; finished in 0.60s

cargo test -p aineo-cli --test cli 命令行登记保留入口反斜杠
running 1 test
test 命令行登记保留入口反斜杠 ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 29 filtered out; finished in 0.12s
```

- `cargo fmt --all`、`cargo fmt --all -- --check`、`cargo clippy --all-targets -- -D warnings` 和 `git diff --check` 均退出 0。
- `target/debug/aineo.exe guide` 退出 0，实际输出含「按扩展名推断 `format`（json、toml、ini、yaml）」及 YAML 点分路径说明。
- `cargo test` 退出 1，停在 CLI 进程停止测试。`cargo test --no-fail-fast` 退出 1，全工作区 300 项通过、3 项失败，其中核心库单元测试 208 项全部通过。

## 风险与未验证项

三个既有测试均在停止测试进程时收到 `taskkill exit code: 1 ERROR: Access denied`。沙箱外重跑 `cargo test` 的审批请求返回 `Rejected("approval request failed")`，未能验证这三项在沙箱外的结果。

```text
test 后台启动和停止同步到列表和详情 ... FAILED
test 启动读日志再停止 ... FAILED
test 停止运行中的软件 ... FAILED
error: 3 targets failed:
    `-p aineo-cli --test cli`
    `-p aineo-cli --test mcp`
    `-p aineo-core --test launch`
```

- `cargo xtask gate` 未运行，按分工由主会话执行。未操作真实 Auto Dark Mode 配置或验证软件热重载。
- YAML 配置要求映射键为不重复的标量。显式标签可能改变目标类型，带标签的目标标量拒绝编辑。超出 JSON 能表示的数值范围时，读取结果受 JSON 数值类型限制。
- winsplit 0.1.0 会跳过空参数。含双引号时按 Windows 规则处理，单引号按字面保留。

## 待确认术语 / 需要设计决策的问题

无。
