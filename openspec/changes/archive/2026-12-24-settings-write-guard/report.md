# settings-write-guard 交付报告

## 状态

完成。八个指定场景和两个补充场景均通过。全量测试有三个原有进程停止用例受权限限制，正式门禁由主会话执行。

## 改动文件

- `crates/aineo-core/src/settings.rs` 统一单项写入校验，公开上下限，统一 Windows 配置路径分隔符，并新增八个核心测试。
- `crates/aineo-core/src/profile.rs` 复用 `settings::problem`，保留配置方案原有判断和提示。
- `crates/aineo-core/src/settings/document.rs` 移除重复类型判断，按原文插入 INI 新键或新节，再用 rust-ini 解析并按设置项类型回读。
- `crates/aineo-cli/tests/cli.rs` 验证越界时非零退出、提示原因、不创建配置文件，以及设置视图的 JSON 输出。
- `apps/desktop/src/model/settings.ts` 为设置项增加可空上下限，解析数字时检查范围。
- `apps/desktop/src/model/settings.test.ts` 覆盖超过上下限、边界、范围内、单侧限制及未声明范围。
- `apps/desktop/src/SoftwareSettings.tsx` 向 SpinButton 和提交判断传递同一组上下限。
- `docs/manifest.md` 明确上下限同时约束单项写入、配置方案预览与套用。
- `openspec/changes/settings-write-guard/report.md` 记录决策、测试输出和未验证项。

## 关键决定与理由

- #011 的旧实现已经在 `Document::edit` 拒绝错误类型和无效选项，但提示笼统且漏掉数值范围。将配置方案原有的判断原样移至 settings，在单项写入获取写锁、创建备份前校验，错误带设置项 ID 和配置路径。配置方案仍在原来的比较阶段校验。
- #012 在配置路径展开后把正斜杠替换为系统分隔符，保留父目录及链接检查。展开失败时，视图中的清单路径也统一分隔符。通用变量展开不变。`Backup` 只有文件名，没有配置路径字段，保留现有格式。配置读写和还原沿用 `config_path`。
- #013 只扫描原文行以定位插入点，目标节和键由 rust-ini 确认。空节紧跟节标题插入，已有键沿用原文替换。只有文件不存在时使用 rust-ini 生成。数字 `1` 和文本 `"1"` 可写成相同的 INI 文本，新增后按设置项类型比较回读值，无法一致还原就拒绝写入。

## 测试

覆盖规格八个场景，另补两个 INI 场景，检查空节、BOM、冒号分隔、末行无换行，以及回读类型不一致时原文和备份不变。文件测试使用临时目录。

### 红

实现前运行以下 Rust 测试，退出码 1。下列输出摘录省略路径和字节数组。

```text
cargo test -p aineo-core -p aineo-cli --no-fail-fast --lib --test cli -- settings::tests:: 命令行写入越界被拒绝
test 命令行写入越界被拒绝 ... FAILED
assertion failed: !output.status.success()
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 30 filtered out; finished in 0.78s

test settings::tests::写入类型和可选值校验 ... FAILED
test settings::tests::ini新增节追加到末尾 ... FAILED
test settings::tests::ini新增键保留注释 ... FAILED
test settings::tests::写入超出范围被拒绝 ... FAILED
test settings::tests::设置视图带上下限 ... FAILED
test settings::tests::配置路径统一反斜杠 ... FAILED
called `Result::unwrap_err()` on an `Ok` value: SetOutcome { needs_restart: false, backup: Some(Backup { name: "20261222-033448-152.json" }) }
assertion failed: !path.contains('/')
test result: FAILED. 19 passed; 6 failed; 0 ignored; 0 measured; 189 filtered out; finished in 1.00s
```

两个补充测试首次运行也都失败，退出码 101。

```text
cargo test -p aineo-core --lib -- ini空节 ini新增键回读
test settings::tests::ini新增键回读不一致拒绝写入 ... FAILED
test settings::tests::ini空节和末行可新增键 ... FAILED
test result: FAILED. 0 passed; 2 failed; 0 ignored; 0 measured; 214 filtered out; finished in 0.06s
```

桌面默认进程池在沙箱遇到 `spawn EPERM`，改用本地 Vitest 线程池后首次执行断言失败，退出码 1。

```text
node node_modules/vitest/vitest.mjs run --pool=threads src/model/settings.test.ts
FAIL  src/model/settings.test.ts > 数字超出范围视为无效
AssertionError: expected 999 to be undefined
Tests  1 failed | 6 passed (7)
```

### 绿

以下定向测试退出码 0，摘录新增用例和测试汇总。

```text
cargo test --workspace --lib --test cli -- settings::tests:: 命令行写入越界被拒绝 profile::tests::
test 命令行写入越界被拒绝 ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 30 filtered out; finished in 0.19s

test settings::tests::ini新增键回读不一致拒绝写入 ... ok
test settings::tests::ini新增键保留注释 ... ok
test settings::tests::ini新增节追加到末尾 ... ok
test settings::tests::写入类型和可选值校验 ... ok
test settings::tests::ini空节和末行可新增键 ... ok
test settings::tests::设置视图带上下限 ... ok
test settings::tests::配置路径统一反斜杠 ... ok
test settings::tests::写入超出范围被拒绝 ... ok
test result: ok. 41 passed; 0 failed; 0 ignored; 0 measured; 175 filtered out; finished in 2.00s
```

`cargo fmt --all`、`cargo fmt --all -- --check`、`git diff --check` 和 `cargo clippy --all-targets -- -D warnings` 均退出 0。

```text
Finished `dev` profile [unoptimized + debuginfo] target(s) in 3m 30s
```

桌面在 `apps/desktop` 运行，Vitest 和 TypeScript 检查退出码均为 0。

```text
node node_modules/vitest/vitest.mjs run --pool=threads src/model/settings.test.ts --reporter=verbose
✓ src/model/settings.test.ts > 数字超出范围视为无效 0ms
Tests  7 passed (7)

node node_modules/vitest/vitest.mjs run --pool=threads
Test Files  11 passed (11)
Tests  36 passed (36)
.\node_modules\.bin\tsc.cmd --noEmit
```

## 风险与未验证项

- `cargo test` 退出 1，首个失败为原有 CLI 进程停止测试。申请在沙箱外重跑时，审批请求提交失败。沙箱内 `cargo test --no-fail-fast` 退出 1，共 309 项通过、3 项失败，三个失败都报告 `taskkill` 访问被拒。未修改或跳过这些用例。
- 未手动操作桌面窗口。按分工未运行 `cargo xtask gate`，未改版本、提交或推送。

```text
test 后台启动和停止同步到列表和详情 ... FAILED
test 启动读日志再停止 ... FAILED
test 停止运行中的软件 ... FAILED
停止软件「demo」失败：taskkill exit code: 1 ERROR: Access denied
error: 3 targets failed:
    `-p aineo-cli --test cli`
    `-p aineo-cli --test mcp`
    `-p aineo-core --test launch`
```

## 待确认术语 / 需要设计决策的问题

无。
