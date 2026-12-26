# tray-menu-hold 交付报告

状态：代码完成，待真机验收。Codex 写完实现和 5 个测试后额度用完中断（exit=1），审查修正和本报告由主会话完成。

## 改动文件
- `apps/desktop/src-tauri/src/tray/hold.rs` 记菜单开着的次数，暂存最新一份内容。
- `apps/desktop/src-tauri/src/tray.rs` 自己弹右键菜单；刷新经暂存决定何时替换；命令表保留当前和上一份。

## 审查修正
Codex 版在 `show_menu()` 返回后立刻标记关闭，只把替换换线程排队。但右键弹出发生在 tao 的事件回调里，菜单开着期间到达的主线程任务会被 tao 攒着，回调一返回就执行，早于 `WM_COMMAND`。这时已标成关着，刷新会立即换菜单，点击会丢。
改为「标记关闭」本身也从别的线程排队，落在 `WM_COMMAND` 之后。收尾执行前菜单可能又打开，所以按次数记，补了场景 6。

## 测试
### 红
Codex 首轮（保持旧行为）：
```text
test tray::hold::tests::没有新内容时关上不替换 ... ok
test tray::hold::tests::菜单关着时立即替换 ... ok
test tray::hold::tests::开着期间多次刷新只留最后一次 ... FAILED
test tray::hold::tests::菜单开着时刷新留到关上再换 ... FAILED
test tray::tests::换菜单后旧菜单的点击仍有效 ... FAILED
test result: FAILED. 2 passed; 3 failed
```
场景 6（对 Codex 版）：
```text
test tray::hold::tests::上次关闭的收尾不放行再次打开的菜单 ... FAILED
  left: None
 right: Some("新菜单")
```
### 绿
```text
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 6 filtered out
```

## 未验证
真实弹出、二级菜单停留、刷新完成后再点菜单项，单测覆盖不到，需真机验收。
