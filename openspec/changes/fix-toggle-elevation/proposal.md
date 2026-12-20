# fix-toggle-elevation：系统命令输出按 OEM 代码页解码（#007）；最高权限计划任务的开关改为「先查后做」，接管后不再需要 UAC（#008）

用户已批准，直接开工。tray-hub 的「先保存原值再改、恢复时核对归属」做得很稳，这单的「先查后做」是同一个思路。

## 背景（已核实的事实）
- 真机：计划任务 `\AutoHideTaskbarToggle` 的 RunLevel 为 Highest，作者是用户本人。aineo 以普通完整性级别运行（Medium Mandatory Level），对它执行 `schtasks /Change /DISABLE` 会失败。
- 开关关闭时先停了进程，再改计划任务才失败，结果停在 mixed 状态（#008）。
- `toggle/system.rs::execute` 用 `String::from_utf8_lossy` 解码 schtasks、reg、taskkill 的输出。中文 Windows 上这些工具输出的是 OEM 代码页（936，也就是 GBK），所以报错显示成乱码（#007）。
- 系统的 OEM 代码页存在注册表 `HKLM\SYSTEM\CurrentControlSet\Control\Nls\CodePage` 的 `OEMCP` 值里（字符串，比如 "936"）。
- 用户的硬性要求：不能每次开机都弹 UAC。只有用户本人主动操作时，才可以弹一次。

## 要做
1. **#007 解码**：新增 `crate::oem::decode(bytes) -> String`。
   - 先看是不是合法 UTF-8，是就直接返回。
   - 否则读 `OEMCP`（用 `winreg`，仅限 Windows），用 `codepage::to_encoding` 换成 encoding_rs 的编码去解码。读不到时退回 `from_utf8_lossy`。
   - `execute` 以及其他解码系统命令输出的地方（`launch.rs` 停进程处等）一律改用它。
   - 禁止手写编码表。
2. **#008 先查后做**：
   - 开关执行前，先对每一步做权限预检，接口为 `Host::can_change_task(name) -> Result<bool>`。正式实现用 PowerShell 的 `Get-ScheduledTask` 读 `Principal.RunLevel`：Highest 且当前进程没有提权时返回 false。
   - 有任何一步做不了，就整体不做，返回专门的错误 `NeedsTakeover`，文案为：「这个开机自启是最高权限计划任务，需要管理员才能修改。点「接管自启」授权一次，以后开关不再弹窗。」。
   - 如果某一步中途失败，把已经做了的步骤回退（比如重新启动刚停掉的进程），不留下 mixed 状态。
3. **接管自启**：`toggle::takeover(home, id)`，桌面开关旁出现「接管自启」按钮，CLI 是 `aineo toggle <id> <toggle> --takeover`。
   - 用 migrate 现有的一次性提权通道（`elevated` 白名单）执行：导出旧任务 XML，存进 `apps/<id>/autostart.json`；新建 `\aineo\<id>`，触发器和权限级别照旧，动作改成 `"<aineo 根目录>\aineo.exe" autostart <id>`；最后删除旧任务。
   - 清单里这个开关的 autostart 改写为 `{ aineo = "<id>" }`。
   - 白名单加上这一步，并沿用现有的锁检查和内容哈希。
4. **`aineo autostart <id>`**（隐藏子命令，计划任务调用）：
   - `apps/<id>/autostart.json` 里 `enabled = false` 时，直接退出，返回 0。
   - 否则按清单启动软件，用 launch::launch Detached，这样运行状态有记录。
   - 计划任务本身是最高权限，子进程继承权限，开机时不弹 UAC。
5. **已接管的开关**：autostart 来源是 `{ aineo = … }` 时，开关的开和关只改写 `autostart.json` 的 enabled，再加上启停进程，全程不需要管理员。
   - 状态读取以 enabled 为准，同时核对 `\aineo\<id>` 任务存在；任务不存在就报出来，不默认算作「开」。
6. **还原**：
   - `restore_migration` 和 `teardown --restore` 遇到有 `autostart.json` 的软件时，按导出的 XML 恢复旧任务，并删除 `\aineo\<id>`。
   - migrate 迁移时如果已经接管过，复用 `\aineo\<id>`，只更新清单路径。
   - migrate 新建的 `\aineo\<id>` 也统一改用 `aineo.exe autostart <id>` 作为动作。
7. **桌面**：开关报 `NeedsTakeover` 时，在开关下方显示说明和「接管自启」按钮，不弹 toast。接管期间禁用开关。

## 不做
- 对外部的最高权限任务做静默提权或绕过 UAC；改 RunKey 型自启，那种本来就不需要管理员。

## 场景清单
- 场景 1：GBK 字节（「拒绝访问」的 GBK 编码，测试里写死字面量）在 OEMCP=936 时解出中文；合法 UTF-8 原样返回 → `aineo_core::oem::tests::按OEM代码页解码`（代码页通过参数注入测试，不读真实注册表）
- 场景 2：最高权限任务、未提权 → 关开关返回 NeedsTakeover，进程没被停（假 Host 记录状态不变） → `aineo_core::toggle::tests::最高权限任务先查后做`（issue #008）
- 场景 3：两步里的第二步失败 → 第一步被回退，状态与操作前一致 → `aineo_core::toggle::tests::中途失败回退`
- 场景 4：接管：导出旧 XML、建 \aineo\<id>，动作为 `aineo.exe autostart <id>`、删除旧任务、清单改成 `{ aineo = id }`，管理员步骤合并成一次提权；用户拒绝提权时什么都不变 → `aineo_core::toggle::tests::接管自启一次提权`
- 场景 5：已接管后关开关 → enabled=false、进程停止、没有任何需要管理员的步骤；`aineo autostart <id>` 在 enabled=false 时不启动软件，enabled=true 时启动 → `aineo_core::toggle::tests::接管后开关免提权`
- 场景 6：还原迁移、teardown --restore → 用导出的 XML 恢复旧任务，并删除 \aineo\<id> → `aineo_core::migrate::tests::还原接管的自启`
- 场景 7：CLI `aineo toggle x enabled off` 遇到最高权限任务 → 退出码非 0，输出包含「接管自启」，且不含乱码 → `tests/cli.rs::最高权限开关提示接管`
- 场景 8：桌面纯逻辑：错误为 NeedsTakeover 时显示接管按钮 → `src/model/settings.test.ts`「需要接管时显示按钮」

## 决策
- 接管后由 `aineo.exe autostart <id>` 读 enabled 决定是否启动，不去改计划任务本身：用户不要每次开机弹 UAC，也不要每次切开关弹 UAC。只在接管那一次提权，以后开关只改 aineo 目录里的文件。
- 风险说明：`\aineo\<id>` 以最高权限运行 aineo 目录里的程序，而 aineo 目录普通用户可写。这和原来最高权限任务直接运行 Documents 里的 exe 属于同一类信任边界，没有扩大攻击面的类别，所以写进文档，提醒不要把 aineo 装在多人共用的可写目录。
- 先查后做加中途失败回退：不留 mixed 半成品，issue #008 的直接教训。

## 术语
| 术语 | 含义 | 代码里叫 | 别名/不要说 |
|---|---|---|---|
| 接管自启 | 一次提权把软件的开机自启换成 aineo 的计划任务，以后开关免提权 | `takeover` | 搬自启 |

## 依赖
- `encoding_rs 0.8.44`：按代码页解码。`codepage 0.1.3`：把代码页号换成 encoding_rs 的编码。`winreg 0.56.0`（仅 Windows）：读 OEMCP。三者均由主会话加入 aineo-core。
