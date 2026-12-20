# 008 「最高权限」计划任务的开关关不掉，且关了一半
- 版本/设备：main cc5af3d · NeosPC
- 复现：1. 「双击任务栏隐藏」运行中，计划任务 AutoHideTaskbarToggle（RunLevel=Highest） 2. 在 aineo 里关掉开关
- 期望 / 实际：期望进程停止、自启关闭；实际进程已停，`schtasks /Change /DISABLE` 失败，开关停在「部分开启」，下次登录又自启
- 证据：work/shots/issue-007-008.png
- 模块：crates/aineo-core/src/toggle.rs、toggle/system.rs、migrate（\aineo\<id> 任务）
- 根因：普通权限进程不能修改最高权限的计划任务；开关先做了能做的步骤，没有事先确认每一步都做得了
- 关联：#007

修复：7d43de0 · 测试：aineo_core::toggle::tests::最高权限任务先查后做、中途失败回退、接管自启一次提权、接管后开关免提权 · 版本：main
