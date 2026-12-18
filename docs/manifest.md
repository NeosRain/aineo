# 清单格式 aineo.toml（草案）

> 草案，第一个规格落地时以测试为准，再回写这里。

```toml
id = "admask"                 # 软件 ID：小写字母、数字、连字符
name = "广告遮罩"
version = "1.2.0"
description = "视频广告打码"
entry = "app/admask.exe"      # 相对软件文件夹

[source]
kind = "github-release"       # github-release | git | local
repo = "someone/admask"
asset = "admask-*.zip"
sha256 = "..."

[links]
homepage = "https://github.com/someone/admask"
```

软件文件夹布局：

```
apps/<id>/
├─ aineo.toml     清单（有它即登记）
├─ app/           本体
├─ src/           源码（可选，「查看代码」时 clone）
└─ config/        软件配置，更新不覆盖
```
