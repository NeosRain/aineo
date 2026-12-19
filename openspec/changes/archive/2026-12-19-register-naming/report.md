# register-naming 交付报告

## 状态

部分完成。原规格六个场景和新增的冲突场景全部通过。当前工作树与主工作树的 tasks.md 均仍以「注意」结束，未见新增设计回答或审查意见，尚无法核对追加要求。

## 改动文件

- `crates/aineo-core/src/registry.rs` 识别 15 种构建输出文件夹，按入口来源取名，保留显式 ID 检查优先级。
- `crates/aineo-core/src/id.rs` 增加登记专用的拼音转换和混排测试。
- `crates/aineo-core/src/registry/tests.rs` 增加五个指定场景和一个显式 ID 冲突回归测试。
- `openspec/changes/register-naming/report.md` 记录实现决定、红绿输出和验证限制。

## 关键决定与理由

- issue #001 的根因是直接用输出文件夹名生成 ID。现在自动发现唯一 exe 时，复用同一次检测结果取名和写入口。测试重新扫描落盘清单，确认 HotkeyHint.exe 得到 HotkeyHint 和 hotkeyhint。关闭 issue 留给主会话。
- 指定入口时，向上跳过连续的构建输出目录，忽略大小写。到根仍找不到名字时提示 --id。若已指定 ID，则用它作名字，使提示可执行。
- 只在登记生成默认 ID 时用已有的 pinyin 转换汉字，再调用原有 slugify。保留显示原文、GitHub 安装规则和已有清单。
- 显式 ID 先检查合法性与占用，避免缺少 exe 掩盖冲突。保留原有 1–64 位限制。

## 测试

### 红

首次 `cargo test -p aineo-core --lib` 失败，输出摘录如下。普通文件夹和全符号场景原本已通过。

```text
test id::tests::汉字转拼音后再生成id ... FAILED
test registry::tests::中文文件夹名生成拼音id ... FAILED
test registry::tests::构建输出文件夹加入口时取上级文件夹名 ... FAILED
test registry::tests::构建输出文件夹取exe名作名字 ... FAILED
  left: "dist"
 right: "hotkeyhint"
test result: FAILED. 27 passed; 4 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.71s
```

补测显式 ID 冲突时首次失败。

```text
test registry::tests::构建输出文件夹显式id已占用时优先提示更换 ... FAILED
assertion failed: error.to_string().contains("--id")
```

### 绿

`cargo test -p aineo-core --lib` 退出码 0，包含全部原有 registry 测试。

```text
test id::tests::汉字转拼音后再生成id ... ok
test registry::tests::中文文件夹名生成拼音id ... ok
test registry::tests::普通文件夹名不受影响 ... ok
test registry::tests::无法生成id时提示指定 ... ok
test registry::tests::构建输出文件夹加入口时取上级文件夹名 ... ok
test registry::tests::构建输出文件夹显式id已占用时优先提示更换 ... ok
test registry::tests::构建输出文件夹取exe名作名字 ... ok
test result: ok. 32 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.57s
```

`cargo fmt --all`、`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings` 均退出 0。

## 风险与未验证项

- `cargo test` 在 CLI 停止进程测试失败。续跑 `cargo test --no-fail-fast` 退出 101，72 项通过，2 项失败。CLI 的「后台启动和停止同步到列表和详情」与 core 的「停止运行中的软件」均报 `taskkill exit code: 1 ERROR: Access denied`。沙箱外复测审批请求失败，未改动进程管理逻辑。按分工由主会话运行 `cargo xtask gate`。
- 未在真实盘符根创建目录验证祖先全为输出目录的情况。拼音按库默认读音，未做多音字纠正。

## 待确认术语 / 需要设计决策的问题

无。待同步新增规格段落。
