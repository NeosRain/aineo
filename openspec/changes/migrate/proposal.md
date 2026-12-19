# migrate：一键迁移进 aineo 目录（带配置、快捷方式、开机自启、系统登记），可还原；卸载 aineo 时可选保留或放回原处

用户已批准，直接开工。上一单 fix-status-a11y 把外部进程识别接进了统一的运行状态，这单迁移前「先确认软件已关闭」就靠它。

## 背景（已核实的事实）
- aineo 正式根目录定为 `D:\app\aineo`；迁移目标 = `<根目录>/apps/<id>/app/`（现有拷贝登记的同一位置，`Source::Copy`）。
- 用户定：免安装/自己写的软件支持一键迁移；用安装包装的（Windows「卸载程序」列表里有、即注册表 `HKLM|HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\*` 的 `InstallLocation` 或卸载命令路径落在软件文件夹内）只显示位置、迁移按钮灰掉并注明「安装版软件不建议迁移」。清单可写 `migrate = false` 强制禁止。
- 迁移时自动接管开机自启并删掉旧的；需要管理员权限的工具默认用 aineo 建的计划任务自启（只在迁移那次弹一次 UAC，以后开机不弹）。
- 两个真实对象：
  - 双击隐藏：`C:\Users\neos\Documents\AutoHotkey\ToggleTaskbar.exe`，计划任务 `\AutoHideTaskbarToggle`（登录时、最高权限，动作就是这个 exe）。
  - 平板摄像头：`C:\Program Files\TabletCam\`，开始菜单 `C:\ProgramData\Microsoft\Windows\Start Menu\Programs\平板摄像头.lnk` 指向它；虚拟摄像头 `tabletcam_vcam.dll` 由 `regsvr32` 登记到系统（改登记需管理员）；不在「卸载程序」列表里。
- 远程 UAC 无效，提权只能在用户本人操作 GUI/CLI 时弹出。

## 要做（细节见 design.md）
1. core `migrate` 模块：`plan(home, id) -> MigrationPlan`（列出要搬的文件夹、目标、找到的快捷方式、自启项、系统登记、是否需要管理员、不能迁的原因）；`run(home, id)` 按计划执行；`restore(home, id)` 按迁移记录逆向还原。迁移前软件必须已停止（运行状态含外部进程），否则报错。
2. 执行顺序（任何一步失败都回滚已做的步骤，原文件夹在确认前绝不删除）：复制文件夹 → 校验（文件数与总大小一致）→ 改清单（source 改 Copy、run 路径改到新位置、记下 `migrated_from`）→ 改快捷方式（开始菜单两处 + 桌面两处里目标在旧文件夹内的 .lnk）→ 接管自启 → 改系统登记 → 写迁移记录 `apps/<id>/migration.json` → 返回「可以删除旧文件夹了」，由用户确认后 `migrate::remove_old(home, id)` 删除。
3. 接管自启：旧计划任务导出 XML 存进迁移记录 → 新建 `\aineo\<id>`（同样的触发器和权限级别，动作改为新路径）→ 删除旧任务；HKCU Run 键直接改值。清单若有 autostart 开关，改成指向新任务。
4. 系统登记：清单新增 `[[com]] dll = "tabletcam_vcam.dll"`（相对软件文件夹），迁移时旧路径 `regsvr32 /u /s`、新路径 `regsvr32 /s`。
5. 提权：凡需要管理员的步骤（建最高权限计划任务、regsvr32、删除 Program Files 里的旧文件夹）合并成一次：用 `ShellExecute runas` 启动 `aineo.exe elevated <步骤文件.json>`，等待结束并读取结果文件；用户点了「否」→ 整体回滚并提示。不需要管理员的迁移不弹 UAC。
6. 卸载 aineo：`aineo teardown --keep`（保留一切，只删除 aineo 自身的痕迹，下次装回自动读取）/ `aineo teardown --restore`（逐个按迁移记录放回原处、恢复快捷方式/自启/系统登记，再在桌面写 `aineo 还原说明.md`：列出每个软件放回到哪、恢复了哪些自启和快捷方式）。
7. CLI：`aineo migrate <id> [--dry-run]`、`aineo migrate <id> --remove-old`、`aineo restore-migration <id>`、`aineo teardown --keep|--restore`。MCP：`plan_migration`、`migrate_app`、`restore_migration`（删除旧文件夹和 teardown 不开放给 MCP，只能人来点）。
8. 桌面：详情「位置」行旁加「迁移到 aineo」按钮 → 对话框显示计划（会改什么、是否要管理员）→ 执行进度 → 完成后问「删除旧文件夹？」；已迁移的显示「从 … 迁移而来」+「还原迁移」；不能迁的按钮灰掉、悬停显示原因。设置页加「卸载 aineo」分组：两个选项 + 说明。

## 不做
- 主分类、GitHub 主页（另一单 category-homepage）；API 连接、托盘（第三、四批）；迁移安装版软件；迁移正在运行的软件。

## 场景清单
- 场景 1：免安装软件迁移 → 文件完整复制到 apps/<id>/app、清单指向新位置、迁移记录写好、旧文件夹仍在 → `aineo_core::migrate::tests::迁移复制并改清单`
- 场景 2：确认删除旧文件夹 → 删掉；未迁移的软件调用 → 报错 → `aineo_core::migrate::tests::确认后删除旧文件夹`
- 场景 3：中途失败（如快捷方式改写失败）→ 已复制的新文件夹删除、清单还原、旧的一切原样 → `aineo_core::migrate::tests::中途失败整体回滚`
- 场景 4：有计划任务自启 → 导出旧任务、建 \aineo\<id> 指向新路径、删旧任务；还原迁移 → 用导出的 XML 恢复旧任务、删新任务 → `aineo_core::migrate::tests::接管计划任务自启`、`aineo_core::migrate::tests::还原迁移恢复旧计划任务`
- 场景 5：开始菜单/桌面快捷方式指向旧文件夹 → 改成新位置；还原 → 改回 → `aineo_core::migrate::tests::改写快捷方式并可还原`
- 场景 6：清单有 [[com]] → 先注销旧、再登记新，且这些步骤标记为需要管理员 → `aineo_core::migrate::tests::系统登记换到新位置`
- 场景 7：需要管理员的步骤合并成一次提权；用户拒绝提权 → 整体回滚 → `aineo_core::migrate::tests::拒绝提权时回滚`
- 场景 8：安装版（卸载列表里有）或 migrate=false → plan 给出不能迁的原因，run 拒绝 → `aineo_core::migrate::tests::安装版不能迁移`
- 场景 9：软件正在运行（含外部启动）→ 拒绝迁移并提示先关闭 → `aineo_core::migrate::tests::运行中不能迁移`
- 场景 10：teardown --restore → 每个已迁移软件放回原处、自启/快捷方式/登记恢复、桌面说明文档列出全部 → `aineo_core::migrate::tests::卸载还原全部并写说明`；--keep → 不动软件 → `aineo_core::migrate::tests::卸载保留不动软件`
- 场景 11：CLI `aineo migrate x --dry-run` 打印计划不改任何东西 → `tests/cli.rs::迁移预演不改动`
- 场景 12：桌面纯逻辑：迁移按钮状态（可迁/灰掉+原因/已迁移可还原）→ `src/model/migrate.test.ts`

## 决策
- 迁移=复制+确认后再删旧的，且全程可回滚、可还原：理由是用户的软件多为自己写的，不能出现搬坏又回不去。
- 需要管理员的步骤合并为一次提权；自启改用 aineo 建的计划任务：理由是用户明确不要每次开机弹 UAC。
- 删除旧文件夹、卸载 aineo 不开放给 MCP：不可逆操作只能人点。

## 术语
| 术语 | 含义 | 代码里叫 | 别名/不要说 |
|---|---|---|---|
| 迁移 | 把已登记的免安装软件连同自启、快捷方式、系统登记一起搬进 aineo 目录，可还原 | `migrate` | 搬家 |
| 迁移记录 | 迁移前原样的记录（原路径、旧计划任务 XML、快捷方式原目标、系统登记），用于还原 | `migration.json` | |
| 还原迁移 | 按迁移记录把软件放回原处并恢复原样 | `restore` | |
| 卸载 aineo | 保留（软件和配置留着，装回自动读取）或放回原处（逐个还原并在桌面留说明） | `teardown` | |
