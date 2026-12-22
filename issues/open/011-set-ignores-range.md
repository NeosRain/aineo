# 011 写设置时不按清单的范围和可选值校验
- 版本/设备：0.1.0 · NeosPC
- 复现：1. qtscrcpy 清单 `max-fps` 声明 `max = 240` 2. `aineo set qtscrcpy max-fps 999`（在配置副本上测）
- 期望 / 实际：期望拒绝并提示「数值越界」，不写文件；实际返回成功，配置写成 `MaxFps=999`
- 模块：crates/aineo-core/src/settings.rs `edit`；apps/desktop/src/SoftwareSettings.tsx 数字框未传 min/max
- 根因：校验函数 `profile::problem()`（类型、select 可选值、min/max）只在套用配置方案时调用，单项写入 `settings::edit` 不经过它；CLI、MCP、桌面都走 `edit`，因此三处都漏。桌面 SpinButton 也没把 min/max 传给控件
- 关联：无
