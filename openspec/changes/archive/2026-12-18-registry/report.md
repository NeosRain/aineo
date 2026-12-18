# registry 交付报告

## 状态

完成。13 个规格场景全部通过，工作区共 29 项测试通过。仅修改 tasks.md 指定范围，未加依赖、未改版本号、未提交或推送。

## 改动文件

- `crates/aineo-core/src/lib.rs` 导出根目录、ID、清单和登记模块。
- `crates/aineo-core/src/home.rs` 解析环境变量和便携根目录，并提供软件目录路径。
- `crates/aineo-core/src/id.rs` 生成和校验软件 ID。
- `crates/aineo-core/src/manifest.rs` 定义清单、入口及两种来源，读取时校验 ID 和程序名。
- `crates/aineo-core/src/registry.rs` 实现扫描、查询、登记、卸载、路径检查与登记失败清理。
- `crates/aineo-core/src/registry/tests.rs` 覆盖临时目录中的软件生命周期和路径边界。
- `crates/aineo-cli/src/main.rs` 用 clap 接入五个命令、JSON 输出和中文错误。
- `crates/aineo-cli/tests/cli.rs` 运行真实 CLI 验证输出、退出码、拷贝登记和彻底卸载。
- `docs/manifest.md` 回写字段、目录布局、两种来源示例和旧草案兼容性。
- `openspec/changes/registry/report.md` 记录实现决定和红绿测试证据。

## 关键决定与理由

- ID 采用 ASCII 小写字母、数字和连字符，长度 1–64。自动生成后为空或超长时提示 `--id`。显示名称保留原文件夹名。
- `list --json` 的 `source` 使用种类字符串，`info --json` 返回清单对象。版本、说明和参数可省略，分别读成空字符串和空数组。
- 清单是登记凭据。卸载先核对 ID 和清单，删除目标仅从根目录推导。原地登记按规格删除整个软件文件夹，不按入口或来源路径删除。拷贝登记普通卸载只留配置，若需要彻底清理须在卸载时指定 `--purge`。无清单的残留目录仍占用 ID，拒绝覆盖或再次卸载，防止误删未登记数据。
- 拒绝把目标建在原文件夹内。拷贝和卸载遇到跳转链接时拒绝操作，卸载在删除前检查待删目录树。登记独占创建软件文件夹，拷贝完成后写清单，失败只清理本次创建的目录。
- 沿用术语表的“根目录”，对应规格中的“总目录”。保留 `version`、`--version` 和 `-V`，实测均输出 `aineo 0.0.1`。

## 测试

新增 22 项核心库测试和 3 项 CLI 集成测试。覆盖全部 13 个场景，并检查空入口、引号错误、非递归查找、ID 越界、清单不匹配、保留配置占用 ID、递归拷贝、Windows 目录联接、失败清理及 CLI 错误退出。

### 红

`cargo test -p aineo-cli --test cli` 首次执行失败，命令会话退出码 1。输出节选如下。

```text
running 3 tests
test 找不到软件时给出中文错误并失败退出 ... FAILED
test list和info支持json输出 ... FAILED
test 命令行能指定入口拷贝登记并彻底卸载 ... FAILED

assertion `left == right` failed
  left: Some(0)
 right: Some(1)
called `Result::unwrap()` on an `Err` value: Error("expected value", line: 1, column: 1)

test result: FAILED. 0 passed; 3 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.05s
```

`cargo test -p aineo-core` 首次执行退出码 101，核心接口尚未实现。输出节选如下。

```text
error[E0432]: unresolved imports `crate::home::Home`, `crate::manifest::Source`
 --> crates\aineo-core\src\registry\tests.rs:2:13
  |
2 | use crate::{home::Home, manifest::Source};
  |             ^^^^^^----  ^^^^^^^^^^------
  |                   |               |
  |                   |               no `Source` in `manifest`
  |                   no `Home` in `home`

error[E0425]: cannot find type `RegisterOptions` in this scope
   --> crates\aineo-core\src\registry\tests.rs:116:22
    |
116 | fn copy_options() -> RegisterOptions {
    |                      ^^^^^^^^^^^^^^^ not found in this scope

error: could not compile `aineo-core` (lib test) due to 43 previous errors; 3 warnings emitted
```

### 绿

实现后 `cargo test` 退出码 0。以下为工作区各测试组的输出节选。

```text
running 3 tests
test 找不到软件时给出中文错误并失败退出 ... ok
test 命令行能指定入口拷贝登记并彻底卸载 ... ok
test list和info支持json输出 ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.14s

running 23 tests
test home::tests::没设环境变量时总目录是exe所在文件夹 ... ok
test home::tests::设了环境变量时总目录用它 ... ok
test id::tests::文件夹名转成软件id ... ok
test registry::tests::拷贝不能把目标递归复制进自身 ... ok
test registry::tests::子文件夹里的exe不作为入口 ... ok
test registry::tests::多个exe且没指定入口时不登记 ... ok
test registry::tests::原文件夹正是apps时拒绝写回 ... ok
test tests::查询版本号得到工作区版本 ... ok
test registry::tests::没有清单的文件夹被忽略 ... ok
test registry::tests::指定入口命令被拆成程序和参数 ... ok
test registry::tests::空程序和引号不完整的入口不能登记 ... ok
test registry::tests::已占用的id优先提示更换且不覆盖配置 ... ok
test registry::tests::合法清单的软件被列出 ... ok
test registry::tests::卸载原地登记的软件不碰原文件夹 ... ok
test registry::tests::id重名时拒绝登记 ... ok
test registry::tests::原地登记只写清单不动原文件夹 ... ok
test registry::tests::拷贝登记没有配置时卸载不留空目录 ... ok
test registry::tests::越界的id和不匹配的清单不能用于删除 ... ok
test registry::tests::加copy时本体复制进app目录 ... ok
test registry::tests::清单写错的软件单独报错不影响其他 ... ok
test registry::tests::卸载拷贝登记的软件保留配置_加purge全删 ... ok
test registry::tests::管理目录链接到外部时不读写外部软件 ... ok
test registry::tests::外部链接不能用于拷贝或卸载 ... ok

test result: ok. 23 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.61s

running 1 test
test tests::续接运行从日志里取出最后一段回复并去重 ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

running 2 tests
test util::tests::东八区时间换算成本地日期和运行目录名 ... ok
test util::tests::变更id只收小写字母数字连字符 ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

`cargo fmt --all`、`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings` 和 `git diff --check` 均退出 0。

## 风险与未验证项

- 本次运行环境为 Windows。创建符号链接需要额外权限，独立 PowerShell 验证脚本未获执行审批。已改用 tempfile 测试中的 Windows 目录联接验证越界防护，两个链接测试均通过。Unix 符号链接分支未运行。
- 路径检查与实际文件操作分步进行，未验证其他进程在操作期间恶意替换目录的并发情形。
- 按任务分工，`cargo xtask gate` 留给主会话，未运行。

## 待确认术语 / 需要设计决策的问题

无。
