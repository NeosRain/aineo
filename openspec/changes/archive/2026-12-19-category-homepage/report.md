# category-homepage 交付报告

**状态：完成**。九个规格场景均通过，全量 Rust 测试有三项既有进程停止测试受权限限制。门禁由主会话执行。

## 改动文件

- `crates/aineo-core/src/manifest.rs` 增加可选主分类和主页，验证网址并测试序列化。
- `crates/aineo-core/src/install.rs` 首次安装读取自带分类和标签，自动写入 GitHub 仓库主页。
- `crates/aineo-core/src/prefs.rs` 管理有序分类名单，同步改名和删除并测试默认值与排序。
- `crates/aineo-core/src/registry.rs` 校验分类，按 TOML 字段位置原子修改清单。
- `crates/aineo-core/src/registry/tests.rs` 覆盖名单外拒绝、注释和混合换行保留。
- `crates/aineo-core/tests/install.rs` 是唯一范围外代码文件，复用本地 Release 服务验证安装后的磁盘清单。
- `crates/aineo-cli/src/main.rs` 增加 category、tag、categories，扩展 list 和 info。
- `crates/aineo-cli/tests/cli.rs` 验证分类、标签和查询的端到端行为。
- `crates/aineo-mcp/src/lib.rs` 暴露三个工具，写操作沿用动态记录，列表增加可选字段。
- `crates/aineo-cli/tests/mcp.rs` 按规格第 4 项把工具数量从 20 更新到 23，验证实际读写。
- `apps/desktop/src-tauri/src/api.rs` 将主分类和主页传给软件列表与详情。
- `apps/desktop/src-tauri/src/main.rs` 接入编辑命令和主页打开命令。
- `apps/desktop/src/App.tsx` 提供分组切换和设置页分类管理。
- `apps/desktop/src/Detail.tsx` 提供分类选择、标签编辑和主页按钮。
- `apps/desktop/src/i18n.ts` 集中新增界面文案。
- `apps/desktop/src/model/apps.ts` 实现分类分组、分类搜索和主页按钮文字。
- `apps/desktop/src/model/apps.test.ts` 验证分组、搜索、域名判断和无主页状态。
- `apps/desktop/src/style.css` 设置编辑控件间距和换行。
- `docs/manifest.md` 说明可选字段、兼容性、命令并更新示例。
- `docs/integration.md` 更新接入规范与平板摄像头示例。

## 关键决定与理由

- 未填写的字段在 CLI 和 MCP 的 JSON 中省略，保留旧输出。读取名单外的清单分类时保留原值，桌面归入未分类，用户新指定的分类必须在名单中。
- 通过 toml_edit 获取字节区间，只替换目标内容，避免整份重写丢失独立注释或改变混合换行。分类改名和删除先保存偏好，逐个同步软件，汇总失败路径，保留已成功的修改。
- 使用已有 ureq 的 HTTP URI 类型和 Tauri opener。后端按软件 ID 重读清单并校验协议，原源码按钮仍保留。更新不重新套用自带分类。
- 第 6 项测试放入现有安装集成测试，复用隔离的子进程与本地服务，避免修改全局环境或访问真实仓库。
- 未添加依赖、修改版本、提交或推送。

## 测试

九个指定场景外增加分类移动、清空分类保留注释与混合换行、MCP 读写测试。

### 红

首次 Rust 编译、CLI 和桌面模型失败输出节选。Vitest 默认进程池报 spawn EPERM，改用线程池运行。

```text
error[E0425]: cannot find function `set_category` in module `registry`
error[E0609]: no field `categories` on type `Prefs`
error[E0609]: no field `homepage` on type `Manifest`
命令行改分类和标签 --- FAILED
命令参数错误：error: unrecognized subcommand 'categories'
TypeError: groupByCategory is not a function
TypeError: homepageLabel is not a function
Tests  2 failed | 8 passed (10)
registry::tests::清空分类保留前置注释与换行 --- FAILED
```

### 绿

`cargo test -q -- 分类 github安装自动填主页` 退出 0，依次为 CLI、MCP、核心和安装。桌面目录运行 `node node_modules/vitest/vitest.mjs run --pool threads`，全部通过。

```text
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 12 filtered out; finished in 0.28s
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 9 filtered out; finished in 0.12s
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 81 filtered out; finished in 0.04s
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 20 filtered out; finished in 0.09s
Test Files  3 passed (3)
Tests  16 passed (16)
✓ built in 2.97s
```

`cargo fmt --all` 已运行，`cargo fmt --all --check`、`cargo clippy --all-targets -- -D warnings`、`tsc --noEmit`、Vite 生产构建和 `git diff --check` 均通过。

## 风险与未验证项

- `cargo test -q` 退出 1。继续用 `cargo test --no-fail-fast -q` 跑完，148 项通过、3 项失败，退出 1。既有的「后台启动和停止同步到列表和详情」「启动读日志再停止」「停止运行中的软件」均报 `taskkill exit code: 1 ERROR: Access denied`。提权重跑请求未获执行，未修改进程逻辑或降低断言。
- 未手动启动桌面窗口、点击主页或验证系统浏览器。未运行主会话负责的 `cargo xtask gate`。
- 分类批量同步没有跨文件事务。损坏或不可写的清单可能保留旧值，错误会明确提示名单已保存和未同步的软件。

## 待确认术语 / 需要设计决策的问题

无。
