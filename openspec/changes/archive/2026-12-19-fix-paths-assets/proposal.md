# fix-paths-assets：路径去掉 `\\?\` 前缀；Release 资产按本机架构挑

用户已批准，直接开工。两个 issue 都是真实使用中撞到的，修法是「规格补漏」，不是临时补丁。

## 背景（已核实的事实）

- issue #002：`aineo register D:\…\dist` 后，清单 `source.path`、`run.cwd` 写成 `\\?\D:\…`；`aineo install` 输出的「软件文件夹：\\?\D:\…」也一样。根因：core 里多处用 `Path::canonicalize()`，Windows 上它返回扩展长度路径（registry.rs 约 79、86、212、227、296 行，activity.rs 约 25 行）。
- issue #003：`aineo install BurntSushi/ripgrep` 报错让用户在 `ripgrep-16.0.0-aarch64-pc-windows-msvc.zip`、`…-i686-pc-windows-msvc.zip`、`…-x86_64-pc-windows-gnu.zip`、`…-x86_64-pc-windows-msvc.zip` 里用 `--asset` 选。根因：`install/release.rs` 的 `Release::select` 只按 `windows/win/x64/x86_64` 子串筛，不看本机架构和工具链；而且 `win` 是子串匹配，`darwin` 也会被当成 Windows。

## 要做

### 一、路径（#002）

1. core 里所有 `canonicalize()` 换成 `dunce::canonicalize()`（主会话已加依赖 `dunce`）。它在能安全去掉 `\\?\` 时返回普通路径，规范化、比较、越界检查的语义不变。
2. 写进清单的路径、`App.dir`、错误信息里的路径都不再带 `\\?\`。
3. 已有清单里已经带 `\\?\` 的路径照常能用（不迁移，不报错）。

### 二、资产选择（#003）

把选择逻辑抽成纯函数，便于测试，例如 `fn pick<'a>(names: &[&'a str], arch: &str) -> Pick<'a>`（名字自定），`arch` 取 `std::env::consts::ARCH`（`x86_64` / `aarch64` / `x86`）。规则按顺序：

1. 先保留现有规则：只看 zip 和 exe；排除安装程序（msi、名字含 setup / installer 的 exe）；给了 `--asset` 就按名字精确找；只有一个候选直接用。
2. **按词识别**：资产名转小写后按非字母数字切成词再判断，不做子串匹配（`darwin` 不是 `win`）。`x86_64`、`x86-64` 视为一个架构标记。
3. **系统**：词里有 `linux`、`darwin`、`macos`、`mac`、`osx`、`apple`、`android`、`freebsd` 的排除。
4. **架构**：
   - x86_64 的别名：`x86_64`、`x86-64`、`x64`、`amd64`、`win64`
   - aarch64 的别名：`aarch64`、`arm64`
   - x86 的别名：`i686`、`i386`、`x86`（单独一个词，且不属于 x86_64）、`win32`、`ia32`
   - 有和本机架构一致的资产时，只留这些；没有就只留不带任何架构标记的资产；带其它架构标记的一律排除。
5. **工具链**：剩下多个时，含 `msvc` 的优先于含 `gnu` 的。
6. 剩一个就用它；还剩多个，报错提示 `--asset`，候选只列筛剩的那些；一个都不剩，报错并列出全部 zip/exe 候选，提示 `--asset`。

## 不做

改 `--asset` 的行为、支持 msi / 安装程序、按文件大小或下载量猜、迁移已有清单里的旧路径。

## 场景清单

路径（#002，Windows 上有意义；非 Windows 平台可 `#[cfg(windows)]` 跳过）：
- 场景 1：原地登记后，清单 `source.path` 和 `run.cwd` 不以 `\\?\` 开头（issue #002）→ `registry::tests::清单路径不带扩展前缀`
- 场景 2：登记后 `registry::info` 返回的 `App.dir` 不以 `\\?\` 开头 → `registry::tests::软件文件夹路径不带扩展前缀`
- 场景 3：已有清单的 `source.path` 写成 `\\?\…` 形式，`scan` / `info` 照常读出、`launch` 照常能用 → `registry::tests::旧清单带扩展前缀仍可用`

资产（#003，纯函数测试，在 `install/release.rs` 的 tests 里）：
- 场景 4：ripgrep 那四个资产、本机 x86_64，选中 `…-x86_64-pc-windows-msvc.zip`（issue #003）→ `install::release::tests::按本机架构和msvc挑资产`
- 场景 5：同样四个资产、本机 aarch64，选中 `…-aarch64-pc-windows-msvc.zip` → `install::release::tests::arm64机器挑arm64资产`
- 场景 6：`tool-darwin-x64.zip`、`tool-windows-x64.zip`，选中 windows 那个 → `install::release::tests::darwin不算windows`
- 场景 7：`app-win64.zip`、`app-win32.zip`、本机 x86_64，选中 win64 → `install::release::tests::win64和win32按架构区分`
- 场景 8：只有 `app-arm64.zip` 和 `app.zip`、本机 x86_64，选中 `app.zip`（无架构标记的兜底）→ `install::release::tests::没有本机架构时用无架构资产`
- 场景 9：`a-x64.zip`、`b-x64.zip` 筛不下去，报错含 `--asset`，且候选只列这两个 → `install::release::tests::仍有多个时只列筛剩的候选`
- 场景 10：给了 `--asset` 时完全按名字，不走自动规则（原有测试若已覆盖，注释里标出即可）→ `install::release::tests::指定资产时不自动挑选`

## 依赖

主会话已加：`dunce`（core）。不新增其它依赖。

## 决策

- 用 `dunce` 而不是自己剥前缀：它只在路径能用普通形式表示时才去掉 `\\?\`（超长路径、保留名等情况保持原样），比手写安全。
- 资产按「词」判断：`darwin`、`winrar` 这类子串误判是真实风险，按词切分最省事也最可靠。
- msvc 优先：Windows 上 msvc 版是主流构建，gnu 版多依赖 MinGW 运行时。
