# app-check 接入体检交付报告

**状态：完成**

实现了 `aineo check [<id>] [--json]`。检查单个软件或全部软件，有「必须改」返回 1，只有建议或没有问题返回 0。没有这个软件时沿用原有错误。未提交、未推送，未改版本和依赖。

## 改动文件

- `crates/aineo-core/src/lib.rs` 公开 `check` 模块。
- `crates/aineo-core/src/check.rs` 提供单查、全查、可注入 Host 的接口，汇总程序、计划任务、配置文件和设置项的检查结果。
- `crates/aineo-core/src/check/suggestions.rs` 检查简介、主分类、分组、界面地址、成对操作及疑似凭据的文本设置。
- `crates/aineo-core/src/check/tests.rs` 用临时目录和假 Host 覆盖场景 1–12、16。
- `crates/aineo-core/src/settings/document.rs` 增加只读查询，区分缺键、无法读取的值和已读到的值，保留 `get` 原有语义。
- `crates/aineo-core/src/settings/yaml.rs` 复用节点查找，区分缺失路径和非标量节点。
- `crates/aineo-core/src/launch/matching.rs` 用现有脚本和程序归属判断识别可能导致误停的解释器用法。
- `crates/aineo-core/src/toggle.rs` 抽取进程开关的程序及参数解析，扩展假 Host 模拟计划任务查询失败。
- `crates/aineo-core/src/manifest.rs` 根据 TOML 错误的字节位置计算行号。
- `crates/aineo-core/src/guide.rs` 新增场景 15，检查规范首段的最后一步和体检章节，保留三份示例清单的解析测试。
- `crates/aineo-cli/src/main.rs` 增加命令、文本汇总、JSON 输出与退出码处理。
- `crates/aineo-cli/tests/check.rs` 通过 CLI 验证场景 13、14，包括缺失软件的报错。
- `docs/integration.md` 更新首段并追加「体检」，说明两级含义和常见改法。
- `docs/manifest.md` 增加指向体检章节的链接。
- `openspec/changes/app-check/report.md` 记录实现、验证和未验证项。

## 关键决定与理由

- 以编号清单为准，包含第 16 项只读检查。全查复用 `registry::scan`，坏清单按文件夹名生成报告并与正常软件一起按 ID 排序。单查保留不存在和非法 ID 的错误。
- 解释器名单只用于体检，按 ADR-0005 保持进程识别逻辑不变。共用 `script`、`bundled` 和开关的程序及参数解析逻辑。同一程序且参数与入口相同的开关不重复报误停风险。
- 计划任务只查能否读取，已关闭仍通过。接管自启按现有规则查询 `\aineo\<id>`，跳过注册表自启。不调用进程查询、启动、设置写入或动态记录接口。
- 不输出设置值和参数。对可能回显输入的配置解析错误只报告文件、格式和改法。清单类型错误隐藏传入值。本机网址按 localhost 和 IPv4、IPv6 回环地址判断，用已有 URI 库解析，建议里只保留协议、主机和显式端口。
- JSON 和 YAML 的 null 按未设置处理。TOML 没有 null，非有限浮点数转成 JSON 时也会得到 null，体检将这种情况报告为数值越界。

## 测试

改动前运行 `cargo test -p aineo-core --lib -- toggle:: launch::`。沙箱内既有的「真实进程按脚本区分」因 taskkill 拒绝访问，退出 1。获准在沙箱外复跑，退出 0。

```text
test result: ok. 30 passed; 0 failed; 0 ignored; 0 measured; 212 filtered out; finished in 0.57s
```

### 红

核心先用空报告占位以运行行为断言。`cargo test -p aineo-core --lib -- check::tests guide::tests` 首次退出 1，原有示例清单测试通过，新增的核心和规范测试失败。输出节选如下。

```text
running 15 tests
test guide::tests::接入规范以体检收尾 ... FAILED
test guide::tests::接入规范示例清单都能解析 ... ok
test check::tests::入口或工作目录不在了必须改 ... FAILED
test check::tests::操作和开关缺少程序或计划任务 ... FAILED
test check::tests::没写简介或主分类 ... FAILED
test check::tests::像凭据的设置提醒核对 ... FAILED
test check::tests::超过八项设置没分组才提醒 ... FAILED
test check::tests::成对按钮建议合成开关 ... FAILED
test check::tests::有打开界面的操作却没写地址 ... FAILED
test check::tests::配置没生成或找不到设置项 ... FAILED
test check::tests::清单写坏时指出行号且不影响其他软件 ... FAILED
test check::tests::配置文件格式坏了必须改 ... FAILED
test check::tests::体检不改动任何文件 ... FAILED
test check::tests::共用程序没写明脚本必须改 ... FAILED
test check::tests::当前值与声明不符且不显示原值 ... FAILED

test result: FAILED. 1 passed; 14 failed; 0 ignored; 0 measured; 241 filtered out; finished in 0.02s
```

`cargo test -p aineo-cli --test check` 首次退出 1，错误为 `unrecognized subcommand 'check'`。

```text
running 2 tests
test 只有建议也算通过 ... FAILED
test 检查全部并给出总数 ... FAILED

test result: FAILED. 0 passed; 2 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.65s
```

场景 5 补充 TOML 的 `inf` 后也先跑出失败，漏报了限额。

```text
  left: ["setting.flag", "setting.count", "setting.mode", "setting.switch", "setting.list", "setting.map"]
 right: ["setting.flag", "setting.count", "setting.mode", "setting.switch", "setting.list", "setting.limit", "setting.map"]
```

### 绿

`cargo test -p aineo-core --lib -- check::tests guide::tests` 退出 0。13 个体检场景、1 个首段场景及原有的示例清单测试全部通过。

```text
running 15 tests
test guide::tests::接入规范以体检收尾 ... ok
test guide::tests::接入规范示例清单都能解析 ... ok
test check::tests::像凭据的设置提醒核对 ... ok
test check::tests::成对按钮建议合成开关 ... ok
test check::tests::没写简介或主分类 ... ok
test check::tests::配置没生成或找不到设置项 ... ok
test check::tests::超过八项设置没分组才提醒 ... ok
test check::tests::入口或工作目录不在了必须改 ... ok
test check::tests::配置文件格式坏了必须改 ... ok
test check::tests::清单写坏时指出行号且不影响其他软件 ... ok
test check::tests::操作和开关缺少程序或计划任务 ... ok
test check::tests::当前值与声明不符且不显示原值 ... ok
test check::tests::体检不改动任何文件 ... ok
test check::tests::有打开界面的操作却没写地址 ... ok
test check::tests::共用程序没写明脚本必须改 ... ok

test result: ok. 15 passed; 0 failed; 0 ignored; 0 measured; 241 filtered out; finished in 0.03s
```

`cargo test -p aineo-cli --test check` 退出 0。

```text
running 2 tests
test 检查全部并给出总数 ... ok
test 只有建议也算通过 ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.88s
```

抽取共用逻辑后在沙箱外复跑 `cargo test -p aineo-core --lib -- toggle:: launch::`，退出 0。

```text
test result: ok. 30 passed; 0 failed; 0 ignored; 0 measured; 226 filtered out; finished in 0.64s
```

工作区 `cargo test --quiet` 在沙箱外退出 0，各测试目标合计 355 项通过，0 项失败。以下为核心库和出现套接字提示的测试组输出节选。

```text
test result: ok. 256 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 6.01s
[12744] unable to set SO_KEEPALIVE on socket: Input/output error
test result: ok. 21 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 4.44s
```

已运行 `cargo fmt --all`。`cargo fmt --all -- --check`、`cargo clippy --all-targets -- -D warnings` 和 `git diff --check` 均退出 0。

## 风险与未验证项

- 按要求未用体检命令检查真实软件目录或真实计划任务。新增测试只用临时目录和假 Host，CLI 测试清单不含计划任务。未复跑提案中的 10 份真实清单。
- 工作区测试有上述 SO_KEEPALIVE 提示，对应测试组全部通过。未调查该提示的环境原因。
- `cargo xtask gate` 按分工由主会话执行，本次未运行，没有门禁回执。

## 待确认术语 / 需要设计决策的问题

无。
