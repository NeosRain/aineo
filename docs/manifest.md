# 软件清单 `aineo.toml`

软件文件夹是根目录下的 `apps/<id>/`。放入合法的 `aineo.toml` 即完成登记。根目录由 `AINEO_HOME` 指定，未设置时使用 aineo 可执行文件所在的文件夹。

## 原地登记

`aineo register <路径>` 默认只创建清单。下面是 `apps/hotkeyhint/aineo.toml` 的 Windows 示例，TOML 单引号字符串里的反斜杠按原样读取。

```toml
id = "hotkeyhint"
name = "HotkeyHint"
version = ""
description = ""

[run]
program = "HotkeyHint.exe"
args = []
cwd = 'C:\Software\HotkeyHint'

[source]
kind = "local"
path = 'C:\Software\HotkeyHint'
```

`source.path` 和 `run.cwd` 都记录原文件夹的规范化绝对路径。卸载会删除整个软件文件夹，原文件夹保持不变。

## 拷贝登记

`aineo register <路径> --id admask --copy --entry "python admask.py"` 会把原文件夹的内容复制到 `apps/admask/app/`。下面是对应的清单示例。

```toml
id = "admask"
name = "AdMask"
version = ""
description = ""

[run]
program = "python"
args = ["admask.py"]
cwd = "app"

[source]
kind = "copy"
```

```text
apps/admask/
├─ aineo.toml     清单
├─ app/           本体，包含 admask.py
├─ config/        软件配置（可选）
└─ logs/          日志（可选）
```

普通卸载删除清单、本体和日志等，只保留 `config/`。若没有配置，软件文件夹一起删除。需要彻底删除时，在卸载时使用 `aineo uninstall admask --purge`。没有清单的文件夹不参与扫描和卸载，保留的文件夹仍占用原 ID。

## 字段和校验

| 字段 | 约定 |
|---|---|
| `id` | 必须与软件文件夹名一致，长度 1–64，只允许 `a-z`、`0-9`、`-`。默认从原文件夹名生成，小写化并合并分隔符，去掉首尾连字符。生成失败或重名时用 `--id` 指定。 |
| `name` | 显示名称，登记时使用原文件夹名。 |
| `version`、`description` | 版本和说明，省略时为空字符串。 |
| `run.program` | 相对工作目录的程序名或 PATH 中的命令，不能是空字符串或纯空白。 |
| `run.args` | 字符串数组，每个元素是一个参数，省略时为空数组。 |
| `run.cwd` | 工作目录，使用绝对路径或相对于软件文件夹的路径。 |
| `source.kind` | 支持 `local` 和 `copy`。原地登记还需要 `source.path`。 |

指定 `--entry` 时按 shell-words 引号规则拆分程序和参数。例如 `npm run dev` 对应 `program = "npm"` 和 `args = ["run", "dev"]`。未指定时只查找顶层的 exe 文件，必须恰好有一个。登记不会启动程序。

旧草案的单字段 `entry` 应拆为 `[run]` 下的三个字段。当前版本不支持旧草案中的远程来源。扫描遇到无效清单时会列出文件夹名和原因，其他软件仍正常显示。
