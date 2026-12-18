# github-install 交付报告

**状态　完成**。在 `ai/github-install` 工作树实现。未加依赖、改版本、提交或推送，未改范围外文件。门禁由主会话运行。

## 改动文件

- `crates/aineo-core/src/lib.rs` 导出安装模块。
- `crates/aineo-core/src/manifest.rs` 增加 `GithubRelease` 和 `Git`，原有清单无需迁移。
- `crates/aineo-core/src/registry.rs` 共享路径检查、错误处理、目录准备和入口解析，扫描时跳过专用暂存目录。
- `crates/aineo-core/src/install.rs` 实现安装、更新、入口选择、重装接续配置和本体替换回滚。
- `crates/aineo-core/src/install/release.rs` 查询最新 Release、筛选资产、流式下载、核对 SHA256 并预检和解压 zip。
- `crates/aineo-core/src/install/git.rs` 调用系统 Git 浅克隆、快进拉取和读取提交号，检查工作树与远端。
- `crates/aineo-core/tests/install.rs` 用本机假服务器、临时裸仓库和 zip 测试场景 17–29 及 7 项边界条件。
- `crates/aineo-cli/src/main.rs` 增加 `install`、`update`，显示位置、版本、资产校验状态或 Git 提交。
- `crates/aineo-cli/tests/cli.rs` 验证新子命令和参数帮助。
- `docs/manifest.md` 补充来源示例、入口和版本规则、更新及重装行为。
- `openspec/changes/github-install/report.md` 记录交付和验证证据。

## 关键决定与理由

- 原扫描会读取点号开头目录里的清单并报错。只忽略 `.staging-<合法 ID>`，其他损坏清单照常报告。暂存目录独占创建，已有目录不接管。重装仅接续唯一内容为真实 `config/` 的目录，不搬动配置。
- zip 写入前逐条检查，拒绝链接、父目录、绝对路径、盘符和 Windows 数据流，允许普通 `./` 前缀。自带清单只取入口、名称和说明，工作目录相对于本体。安装不执行下载的程序。
- 有摘要时始终校验。`--no-verify` 只接受本次安装缺少摘要，更新重新选资产且必须有摘要。新版自带清单优先，否则保留原命令，旧顶层无参数 exe 消失时重新推断。清单未记录入口由谁选择，所以无法区分手动指定和自动识别的同名 exe。
- 更新 Release 先将旧本体移到独占暂存目录，清单就位后再清理。清单替换失败则还原旧本体。若回滚本身失败，保留备份并在错误中报告路径，避免删除唯一可恢复副本。
- 只有查询最新 Release 返回 404 时才克隆。Git 版本取提交号前七位，完整值记入 `rev`。检查本体路径、独立 Git 目录和远端，拒绝外部工作树与替代对象目录。令牌只用于配置的 API 和 GitHub HTTPS 请求，不写入清单或命令行。
- 测试子进程隔离环境，假服务器要求临时生成的 Bearer 值。Windows 沙箱内本地路径克隆的 sh 报 `couldn't create signal pipe, Win32 error 5`，两次沙箱外执行申请均返回 `approval request failed`。Windows 测试改用仅监听 127.0.0.1 的系统 git-daemon 对接临时裸仓库，实际执行浅克隆和快进拉取，结束后停止服务。未访问真实 GitHub。

## 测试

新增 20 个核心集成测试和 1 个 CLI 帮助测试。附加场景覆盖暂存目录占用、越界入口和资产名、更新校验与手动入口、目录联接、清单被锁时回滚、zip 链接与正常相对路径、Git 工作树重定向。

### 红

首次 `cargo test -p aineo-core --test install --offline` 终端退出码 1，编译失败输出节选。

```text
error[E0432]: unresolved import `aineo_core::install`
 --> crates\aineo-core\tests\install.rs:3:5
  |
3 |     install::{install, update, InstallOptions, UpdateOutcome},
  |     ^^^^^^^ could not find `install` in `aineo_core`

error[E0599]: no variant named `GithubRelease` found for enum `Source`
   --> crates\aineo-core\tests\install.rs:127:21
error[E0599]: no variant named `Git` found for enum `Source`
   --> crates\aineo-core\tests\install.rs:203:54
error: could not compile `aineo-core` (test "install") due to 5 previous errors
```

实现过程中分场景运行，以下为行为失败输出节选。

```text
test 多个候选时要求指定资产 ... FAILED
test 只有安装程序时提示不支持 ... FAILED
test 按自带清单或唯一exe确定入口 ... FAILED
test 没有release时clone并要求入口 ... FAILED
test 重装时接上保留的配置 ... FAILED
test release来源更新替换本体保留配置 ... FAILED
test git来源更新拉取新提交 ... FAILED
test 帮助列出安装参数与更新命令 ... FAILED
test 压缩包拒绝符号链接但接受当前目录前缀 ... FAILED
test git更新不能被重定向到外部工作树 ... FAILED
```

### 绿

`cargo fmt --all`、`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test` 均退出 0。工作区共 50 项通过，0 失败。以下节选保留 Windows Git 服务的套接字警告。

```text
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 1.80s
test 帮助列出安装参数与更新命令 ... ok
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.50s
test result: ok. 23 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.85s

running 20 tests
test 原地登记的软件不能更新 ... ok
test 卸载安装来的软件保留配置 ... ok
test release来源更新替换本体保留配置 ... ok
test 按自带清单或唯一exe确定入口 ... ok
test 压缩包拒绝符号链接但接受当前目录前缀 ... ok
test 只有安装程序时提示不支持 ... ok
test 暂存目录不参与扫描且不会被覆盖 ... ok
test 压缩包路径逃逸时拒绝安装 ... ok
test 多个候选时要求指定资产 ... ok
test 只有一个zip时下载校验解压并登记 ... ok
test 更新时不能沿用跳过校验且保留手动入口 ... ok
test 校验不一致时中止且不留痕迹 ... ok
test 不接受越界的入口和资产名 ... ok
test 没有校验值时需要明确跳过 ... ok
test 清单被占用时回滚本体 ... ok
test 重装时接上保留的配置 ... ok
[47376] unable to set SO_KEEPALIVE on socket: Input/output error
test 安装和重装拒绝目录联接 ... ok
[47724] unable to set SO_KEEPALIVE on socket: Input/output error
[48264] unable to set SO_KEEPALIVE on socket: Input/output error
[24868] unable to set SO_KEEPALIVE on socket: Input/output error
test git更新不能被重定向到外部工作树 ... ok
[43708] unable to set SO_KEEPALIVE on socket: Input/output error
test 没有release时clone并要求入口 ... ok
[7904] unable to set SO_KEEPALIVE on socket: Input/output error
test git来源更新拉取新提交 ... ok

test result: ok. 20 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 4.22s
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## 风险与未验证项

- 未连接真实 GitHub、私有仓库或真实代理，未在非 Windows 平台运行。Windows 本地目录直接克隆未验证成功。git-daemon 报 SO_KEEPALIVE 警告，相关克隆、拉取和提交比对测试均通过。
- Git 按规格原地拉取，拉取成功后若写清单失败，工作树可能领先清单，再次更新会重新比对提交号。Release 两次改名之间进程意外中断时未实现自动恢复。
- CLI 自动化覆盖参数帮助，安装和更新行为通过核心公开接口验证。未运行 `cargo xtask gate`，按分工留给主会话。

## 待确认术语 / 需要设计决策的问题

无。
