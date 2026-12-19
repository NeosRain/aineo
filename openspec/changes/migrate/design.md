# migrate 设计

## 系统操作全部放在 trait 后（沿用 toggle 的 Host 思路，可合并成一个 Host）
- 文件：复制目录（保留相对结构）、删目录。
- 快捷方式：列出 `%APPDATA%\Microsoft\Windows\Start Menu\Programs`、`%ProgramData%\Microsoft\Windows\Start Menu\Programs`（递归）、用户桌面、公共桌面下的 `.lnk` 及其 TargetPath/WorkingDirectory/Arguments；改写目标。真实实现用 `powershell.exe -NoProfile -Command` 调 `WScript.Shell` COM（参数经环境变量或临时 JSON 传入，不拼接进命令字符串），不加依赖。公共位置的 .lnk 改写需要管理员 → 归入提权步骤。
- 计划任务：`schtasks /Query /TN x /XML` 导出；`schtasks /Create /TN "\aineo\<id>" /XML 文件` 新建（XML 里 Exec/Command、WorkingDirectory 改成新路径）；`/Delete /F`。查找与软件相关的任务：动作路径落在旧文件夹内的任务（`schtasks /Query /FO CSV /V` 的 "Task To Run" 列）。
- 注册表：HKCU Run 值读写（reg.exe）；卸载列表查询（reg.exe query，HKLM、HKLM\WOW6432Node、HKCU）。
- regsvr32：`%SystemRoot%\System32\regsvr32.exe /s [/u] <dll>`。
- 提权：`ShellExecuteW` 的 runas 用不了 unsafe（workspace 禁 unsafe）→ 用 `powershell.exe -NoProfile -Command Start-Process -Verb RunAs -Wait -FilePath <aineo.exe> -ArgumentList elevated,<步骤文件>`；ERROR_CANCELLED/非零退出当作用户拒绝。`aineo elevated <file>` 只执行步骤文件里白名单内的步骤种类（建/删计划任务、regsvr32、改公共快捷方式、删指定旧文件夹），且所有路径必须落在迁移记录声明的旧/新文件夹内，结果写回同目录 `<file>.result.json`。

## 迁移记录 apps/<id>/migration.json
```json
{ "version": 1, "migrated_at": 0, "from": "C:/…", "to": "D:/app/aineo/apps/x/app",
  "old_removed": false,
  "shortcuts": [{ "path": "…lnk", "target": "旧", "workdir": "旧", "args": "" }],
  "tasks": [{ "old_name": "\\AutoHideTaskbarToggle", "old_xml": "…", "new_name": "\\aineo\\x" }],
  "run_keys": [{ "name": "…", "old": "…" }],
  "com": [{ "dll": "tabletcam_vcam.dll" }] }
```
还原时：旧文件夹已删 → 从新位置复制回去；否则直接用旧文件夹。还原完成后清单 source 恢复为 local 指向原路径，删除 aineo 目录里的副本。

## teardown 说明文档（UTF-8 Markdown，写到当前用户桌面 `aineo 还原说明.md`）
标题、执行时间、每个软件一节：放回的位置、恢复的快捷方式、恢复的计划任务/Run 键、重新登记的组件；末尾说明 aineo 目录可手动删除。
