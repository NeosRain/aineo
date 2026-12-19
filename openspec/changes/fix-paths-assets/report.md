# fix-paths-assets 交付报告

## 状态

完成。13 项新增测试通过，工作区有 3 项原有停止进程测试受沙箱限制。

## 改动文件

以下代码路径相对 `crates/aineo-core/`。

- `src/registry.rs` 用 dunce 规范化登记来源、根目录和待检查路径。
- `src/activity.rs` 让活动记录使用同一形式的根目录。
- `src/registry/tests.rs` 新增普通路径、旧清单启动和超长路径测试，同步原地登记断言的规范化方式。
- `src/install/release.rs` 实现按系统、架构和工具链选取资产，附离线测试。
- `tests/launch.rs` 将工作目录比较两侧都换为 dunce。
- `tests/install.rs` 范围外小改，更新旧场景 20 的歧义样例。
- `apps/desktop/src-tauri/src/main.rs`（仓库根目录起，范围外）打开文件夹时用 core 导出的规范化函数，避免拷贝登记误报越界。
- `apps/desktop/src-tauri/src/api.rs`（仓库根目录起，范围外）桌面详情测试用同一函数构造期望路径，原断言曾因前缀不同失败。
- `openspec/changes/fix-paths-assets/report.md` 记录决策和验证结果。

## 关键决定与理由

- #002 仅在 dunce 能安全转换时使用普通路径。旧清单不迁移，测试把来源和工作目录都写成带前缀的路径，通过扫描、查询和前台运行 cmd.exe 验证退出码 7。
- #003 选择函数显式接收架构，实际安装传入 `std::env::consts::ARCH`。单候选直接使用，显式指定仍精确匹配。多候选先排除其他系统和架构，再优先本机架构。MSVC 只淘汰 GNU，保留未标工具链的候选，避免额外猜测。
- 旧场景 20 的 linux.zip、win.exe、X64.exe 在 x86_64 上按新规格唯一选中 X64.exe，实测旧断言 `unwrap_err()` 失败。换为三个不标架构的 Windows 资产，仍断言列全歧义候选并按指定名称安装。新增测试另验过滤后的候选范围。

## 测试

覆盖指定场景 1–10，另测独立 x86 词、筛空回列和超长根目录。

### 红

`cargo test --offline -p aineo-core --lib -- 扩展前缀 install::release::tests` 首次退出 1，摘录如下。

```text
test install::release::tests::按本机架构和msvc挑资产 ... FAILED
test install::release::tests::没有本机架构时用无架构资产 ... FAILED
test install::release::tests::仍有多个时只列筛剩的候选 ... FAILED
test registry::tests::软件文件夹路径不带扩展前缀 ... FAILED
test registry::tests::清单路径不带扩展前缀 ... FAILED
test registry::tests::旧清单带扩展前缀仍可用 ... ok

test result: FAILED. 2 passed; 10 failed; 0 ignored; 0 measured; 34 filtered out; finished in 0.09s
```

随后单跑超长根目录用例，发现直接比较长短路径会漏掉来源内嵌套。根目录因超长保留前缀，来源却已简化。改为对各级祖先使用 `dunce::simplified` 再与来源比较，恢复建目录前的拒绝行为。

```text
test registry::tests::根目录超长仍不能在来源内登记 ... FAILED
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 46 filtered out; finished in 0.01s
```

### 绿

同一命令退出 0。

```text
test install::release::tests::按本机架构和msvc挑资产 ... ok
test install::release::tests::arm64机器挑arm64资产 ... ok
test install::release::tests::独立的x86才是32位 ... ok
test install::release::tests::无匹配时列全部可安装资产 ... ok
test install::release::tests::仍有多个时只列筛剩的候选 ... ok
test install::release::tests::指定资产时不自动挑选 ... ok
test registry::tests::清单路径不带扩展前缀 ... ok
test registry::tests::软件文件夹路径不带扩展前缀 ... ok
test registry::tests::旧清单带扩展前缀仍可用 ... ok

test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 34 filtered out; finished in 0.07s
```

加上超长根目录测试后，定向命令追加 `根目录超长`，退出 0。

```text
test registry::tests::根目录超长仍不能在来源内登记 ... ok
test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 34 filtered out; finished in 0.07s
```

- `cargo fmt --all`、`cargo fmt --all --check`、`git diff --check` 和 `cargo clippy --offline --workspace --all-targets -- -D warnings` 均退出 0。
- `cargo test --offline --workspace --no-fail-fast -q` 退出 101，97 通过、3 失败。core 单元测试 47/47、安装集成测试 20/20、桌面端 4/4 通过。

## 风险与未验证项

- CLI「后台启动和停止同步到列表和详情」、MCP「启动读日志再停止」、core「停止运行中的软件」均报 `taskkill exit code: 1 ERROR: Access denied`。未改停止逻辑，沙箱外的 `cargo xtask gate` 由主会话执行。
- 未访问真实 GitHub，跨架构选择使用传入的架构值验证。未手动打开桌面窗口或资源管理器。
- 未新增依赖、修改版本、迁移清单、关闭 issue、提交或推送。

## 待确认术语 / 需要设计决策的问题

无。

