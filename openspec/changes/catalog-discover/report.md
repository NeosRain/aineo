# catalog-discover 交付报告

## 状态

完成。八个规格场景全部通过。全工作区测试有三项已有进程停止测试受 Windows 权限限制，排除这三项后 241 项通过。门禁和真机验收由主会话执行。

## 改动文件

| 文件 | 改动 |
|---|---|
| `crates/aineo-core/src/lib.rs` | 导出软件目录模块。 |
| `crates/aineo-core/src/catalog.rs` | 实现索引构建、校验、拉取、缓存、安装和本机状态查询。 |
| `crates/aineo-core/src/catalog/tests.rs` | 用临时目录和本机 HTTP 服务验证目录、上游安装及失败路径。 |
| `crates/aineo-core/src/manifest.rs` | 新增可选的来源标记 `catalog`，复用清单语义校验。 |
| `crates/aineo-core/src/install.rs` | 在安装暂存阶段合并接入声明，共用 Release 更新判断。 |
| `crates/aineo-core/src/registry.rs` | 普通登记保留无目录标记的原行为。 |
| `crates/aineo-core/src/prefs.rs` | 添加目录默认地址、HTTPS 校验、持久化和偏好测试。 |
| `crates/aineo-cli/src/main.rs` | 接入 `catalog build/check/list/install` 和安装动态。 |
| `crates/aineo-cli/tests/cli.rs` | 验证坏清单报错、校验不写文件、生成索引和离线列表。 |
| `crates/aineo-cli/tests/mcp.rs` | 按规格更新工具总数和只读标记，验证组合搜索。 |
| `crates/aineo-mcp/src/lib.rs` | 只新增只读工具 `search_catalog`。 |
| `apps/desktop/src-tauri/src/main.rs` | 接入后台列表、更新检查、已确认的目录安装和地址保存。 |
| `apps/desktop/src/App.tsx` | 接入发现页、设置分组和安装后的软件选中逻辑。 |
| `apps/desktop/src/Discover.tsx` | 实现搜索分类、卡片、刷新重试、确认、进度和结果反馈。 |
| `apps/desktop/src/Detail.tsx` | 缩小首字图标所需的输入字段，供两页复用。 |
| `apps/desktop/src/model/catalog.ts` | 定义目录视图数据、筛选逻辑和状态按钮文字。 |
| `apps/desktop/src/model/catalog.test.ts` | 验证组合筛选与三种按钮文字。 |
| `apps/desktop/src/i18n.ts` | 补充发现页和偏好的中文文案。 |
| `apps/desktop/src/style.css` | 增加自适应网格、卡片、搜索和偏好输入样式。 |
| `docs/catalog.md` | 说明使用方法、目录格式、投稿、缓存与校验边界。 |
| `docs/manifest.md` | 记录可选 `catalog` 字段、兼容性和示例。 |
| `openspec/changes/catalog-discover/report.md` | 按派单要求记录交付结果和验证证据。 |

除明确要求的报告，改动均在 tasks.md 范围内。未更改依赖、版本和 BUGS 索引，未提交或推送。

## 关键决定与理由

- 目录清单沿用普通清单的 `[run]` 和接入校验。仅目录读取时允许省略待安装器填写的来源字段。将可选安装参数放在 `source.asset`、`source.entry`。普通清单仍按原规则解析，缺少 `catalog` 兼容旧格式。
- 将原 `install::install` 的主体提为共用的 `install_with_manifest`。目录清单先校验摘要和条目，再合入暂存清单，成功后一次发布，避免安装成功后第二次写清单失败。保留安装器确定的入口、来源、名称和版本，未提供的描述、主页、标签、分类保留安装器结果。
- 目录安装只接受可校验的 GitHub Release。缺少 Release 时拒绝，防止确认框承诺的 SHA256 校验被绕过。原有按仓库安装的 Git 回退不变。确认后如果仓库或清单摘要变化，要求刷新并重新确认。
- 索引按目录地址绑定缓存，使用规范路径检查和原子写入。新地址不复用旧地址的缓存。偏好要求 HTTPS 根地址，拒绝带凭据、查询参数或片段的网址。清单摘要只能核对与可信索引的一致性。
- 用 ID 匹配本机软件。桌面先展示本机结果，再后台检查每个已安装软件。Release 的标签比较与实际更新共用，单项失败保留已安装。进度使用不定长指示器。
- 规格明确新增一个 MCP 工具，原工具清单测试因此从 31 项调整为 32 项，并校验只读标记。安装仍由原有 `install_app` 提供，未增加 MCP 目录安装入口。

## 测试

覆盖全部八个场景，另测过期重取、跨目录缓存隔离、确认后来源变化、无 Release、资产摘要不符时保留配置、更新查询失败、CLI 成功路径和 MCP 搜索。使用 `tempfile`、回环地址的 `tiny_http` 与隔离子进程，未请求真实目录或 GitHub。

### 红

首次失败输出节选，省略本机绝对路径。以下各命令均退出 1。

```text
cargo test --offline -p aineo-core --lib -q
error[E0425]: cannot find function `install` in this scope
   --> crates\aineo-core\src\catalog\tests.rs:128:17
error[E0609]: no field `catalog_url` on type `Prefs`
   --> crates\aineo-core\src\prefs.rs:268:41
error: could not compile `aineo-core` (lib test) due to 23 previous errors; 1 warning emitted

cargo test --offline -p aineo-cli --test cli 目录校验 -q
目录校验 --- FAILED
命令参数错误：error: unrecognized subcommand 'catalog'
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 24 filtered out; finished in 0.07s

cargo test --offline -p aineo-cli --test mcp 搜索软件目录 -q
搜索软件目录 --- FAILED
{"jsonrpc":"2.0","id":2,"error":{"code":-32602,"message":"tool not found"}}

node node_modules/vitest/vitest.mjs run --pool=threads src/model/catalog.test.ts
 FAIL  src/model/catalog.test.ts [ src/model/catalog.test.ts ]
Error: Cannot find module './catalog' imported from …/src/model/catalog.test.ts
 Test Files  1 failed (1)
```

### 绿

专项测试输出节选，命令均退出 0。桌面命令在 `apps/desktop` 运行。

```text
cargo test --offline -p aineo-core --lib -- catalog::tests prefs::tests::目录地址必须https
test prefs::tests::目录地址必须https ... ok
test catalog::tests::生成目录索引 ... ok
test catalog::tests::没有发布版本拒绝目录安装 ... ok
test catalog::tests::清单校验不符拒绝安装 ... ok
test catalog::tests::目录变化后需要重新确认 ... ok
test catalog::tests::本机状态 ... ok
test catalog::tests::安装失败保留原配置 ... ok
test catalog::tests::下载与缓存 ... ok
test catalog::tests::安装合并接入声明 ... ok
test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 154 filtered out; finished in 0.16s

cargo test --offline -p aineo-cli --test cli --test mcp -- 目录校验 生成和列出软件目录 搜索软件目录 列出全部工具
test 目录校验 ... ok
test 生成和列出软件目录 ... ok
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 24 filtered out; finished in 0.18s
test 列出全部工具 ... ok
test 搜索软件目录 ... ok
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 12 filtered out; finished in 0.07s

node node_modules/vitest/vitest.mjs run --pool=threads
 Test Files  8 passed (8)
      Tests  27 passed (27)

cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 3.73s
```

`cargo fmt --all`、`cargo fmt --all --check`、`git diff --check`、`tsc --noEmit` 和 `vite build` 均退出 0。另用标准库解析文档中的 TOML 和 JSON，复算 SHA256 并核对示例字段，通过。

## 风险与未验证项

`cargo test --offline --no-fail-fast -q` 退出 1。以下三项原有测试都在停止测试进程时失败，错误相同。

```text
后台启动和停止同步到列表和详情 --- FAILED
启动读日志再停止 --- FAILED
停止运行中的软件 --- FAILED
taskkill exit code: 1 ERROR: Access denied
```

沙箱外重跑的审批请求失败，未修改进程管理代码或放宽相关测试。最终执行 `cargo test --offline -q -- --skip 后台启动和停止同步到列表和详情 --skip 启动读日志再停止 --skip 停止运行中的软件` 退出 0，共 241 项通过、3 项过滤。Git 本机测试出现 SO_KEEPALIVE 警告，安装集成测试 21 项通过。

Vitest 默认子进程在沙箱内遇到 `spawn EPERM`，改用线程池完成。Vite 提示主 JS 块 516.45 kB 超过 500 kB 提示阈值。未在真机点击安装，未访问远端仓库。按分工未运行 `cargo xtask gate`、建仓或执行正式目录验收。

## 待确认术语 / 需要设计决策的问题

术语表现有「在线目录 / Catalog」，本次规格使用「软件目录 / catalog」并新增「目录索引 / Index」。实现和文档采用本次规格用语，术语表留给主会话统一。其他设计问题无。
