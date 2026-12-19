---
name: aineo-integrate
description: 为 aineo 管理的新软件生成随附清单，或在用户要求接入 aineo 时为已有软件补充配置文件、设置项、开关和操作。
---

1. 从 `aineo guide`、`get_integration_guide` 或 AINEO.md 读取接入规范。用 `aineo list --json` 检查已有登记。
2. 新建软件用 `aineo new <名字>` 或 `create_app`，在软件文件夹的 app/ 开发，配置留在 config/。已有软件保留用户清单、入口和来源，新增声明写入软件文件夹的 aineo.toml。
3. 根据入口代码、配置加载逻辑和脱敏示例核实键路径与类型。只有确认支持热加载才标 hot。开关引用布尔设置项或已核实的进程和自启项，操作使用逐项参数。省略不适用的段，不写凭据或个人路径。
4. 用 `aineo settings <id> --json` 或 `get_settings` 核对声明及各部分错误。写入测试用临时根目录和配置副本。仅在用户授权时操作真实软件、进程或自启项。
5. 交付清单位置、验证结果、未确认的字段和示例命令。
