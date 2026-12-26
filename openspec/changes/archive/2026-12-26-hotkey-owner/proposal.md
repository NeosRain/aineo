# hotkey-owner：查出组合被谁占用

用户已批准，直接开工。前置 `hotkey-core` 已合入，`Overview` 的 `external`、`system` 和 `owners` 就是给这单留的。

## 背景（已核实）

- Windows 没有公开接口能查全局快捷键是谁注册的。试注册能知道是否被占用（错误 1409），立即释放即可，真机全扫一次不到 0.1 秒。
- 软件退出时系统会释放它的快捷键。真机用测试进程验证：启动后多一个占用，退出后同一个消失，能对应上。
- 真机上有命令行工具频繁启停，不能把它们当成占用者。

## 要做

- `aineo-handles` 加 `hotkey` 模块：给一批（修饰值、虚拟键码），返回哪些已被占用。逐个试注册并立即释放，只有 1409 算占用，其他错误照实返回。更新 crate 说明，它仍是唯一允许 `unsafe` 的地方。非 Windows 返回空。
- `hotkeys::owner`：纯状态机，输入是每次的「占用集合 + 进程表（PID、启动时间、程序路径或名字）」，输出占用者。规则：
  - 组合从占用变为空闲，同一轮里退出的、且早于该组合首次被看到占用就在运行或同期启动的软件是候选。只有一个就是确定。
  - 组合新变为占用，此前 15 秒内启动且仍在运行的软件是候选，标为「可能」。
  - 多次观察取交集逐步缩小；交集为空则以最新一次为准。同一程序的多个进程算一个软件。
  - 没有进程退出却释放了，说明软件自己改了快捷键，不推断。
  - Windows 目录下的程序不作候选。
- 记住结果，存根目录 `hotkeys.json`，原子写入。组合仍被占用且该软件在运行才采用；软件没在运行但组合被占用，视为换了人，回到未知。文件坏了提示并重新开始，不影响其他功能。
- 桌面启动后开一个后台线程：每 2 秒看进程表，有软件启停时及之后 10 秒内扫描，平时每 30 秒扫一次。出错记日志，不弹窗，不退出线程。
- `overview` 加入外部占用：在被占用的组合里去掉已由运行中的 aineo 软件声明并启用的。剩下的列为 `external`，有占用者就给名字，多个候选都给，没有就留空。占用者是 aineo 里的软件时用它的名字。软件没运行、组合却被占用，要判为与外部冲突。
- Windows 保留的组合标 `system`：含 Win 键的全部、F12、Alt+Tab 系列、Alt+Esc、Alt+F4、Alt+空格、Ctrl+Esc、Ctrl+Shift+Esc、Ctrl+Alt+Del。总表不列出它们，`check` 时提示「Windows 保留」。
- `docs/integration.md` 写明能认出和认不出的情况。

## 两单共用的数据格式（不得自行更改）

`Row` 序列化为 JSON：`app_id`、`app_name`、`id`、`label`、`group`、`combo`（标准文本或 null）、`source`（`managed` / `fixed` / `external` / `system`）、`editable`、`enabled`、`owners`（同一组合上所有已启用占用者的名字）、`conflict`、`error`，由本次的 `hotkey-owner` 再加两项：

- `candidates`：外部占用的候选软件名，数组；没认出为空。其他来源为空数组。
- `certain`：候选是否已确定。

外部占用的行：`app_id`、`app_name`、`id`、`label` 都是空字符串，`combo` 有值，`editable` 为假。`check` 返回同样的 `Row`，Windows 保留的组合返回一行 `source = "system"`。`Overview` 是 `{ rows, errors: [{ folder, reason }] }`。`assign` 返回需要重启的软件 id 数组。

## 现有代码要改的地方

- `hotkeys.rs` 的 `External.owner: String` 换成 `candidates` 和 `certain`，`resolve_conflicts` 里外部占用者未知时也要算一个占用者，但不把空名字放进 `owners`。
- `overview` 目前没用 `host`，现在用它判断软件是否在运行。系统探测和进程表要能在测试里换成假的，测试不碰真实快捷键和进程（场景 10 除外）。
- `assign` 已拒绝清空外部和系统占用，保持不变；目标组合是 Windows 保留时仍允许保存，由界面提醒。

## 不做

- 不注入其他进程，不装全局钩子，不模拟按键。
- 不管理外部软件的快捷键。不加 MCP 工具。不改 `apps/desktop/src/`。

## 场景清单

1. 软件退出，它占的组合同时释放，认定是它 → `aineo_core::hotkeys::owner::tests::退出时释放认定占用者`
2. 软件启动后组合被占用，标为可能是它；之后退出时释放，变为确定 → `aineo_core::hotkeys::owner::tests::启动时占用先标可能`
3. 两个软件同时退出，列出两个候选；下次只有一个退出，缩小到一个 → `aineo_core::hotkeys::owner::tests::多次观察缩小范围`
4. 占用之后才启动的短命令行程序退出，不算候选 → `aineo_core::hotkeys::owner::tests::短命进程不算候选`
5. 没有软件退出，组合却释放，不推断占用者 → `aineo_core::hotkeys::owner::tests::自行释放不推断`
6. 重新打开后仍记得占用者；该软件没运行而组合被占用，回到未知 → `aineo_core::hotkeys::owner::tests::记住的占用者会核对`
7. 外部软件占用的组合列在总表里，不能修改；aineo 软件自己占的不重复列 → `aineo_core::hotkeys::tests::外部占用列入总表`
8. aineo 里的软件没运行，它的组合被外部占用，标冲突并给出占用者 → `aineo_core::hotkeys::tests::被外部占用标冲突`
9. 改成 Windows 保留的组合，检查时提示保留 → `aineo_core::hotkeys::tests::系统保留的组合有提示`
10. 测试进程自己注册一个组合，探测结果为已占用，释放后为空闲 → `aineo_handles::hotkey::tests::探测已注册的组合`

场景 10 用少见的 `Ctrl+Alt+Shift+F24`，其余不碰真实系统。

## 依赖

- `aineo-handles` 开启 `windows-sys` 的 `Win32_UI_Input_KeyboardAndMouse`；`aineo-core` 依赖 `aineo-handles`。主会话已加进 `Cargo.toml`。

## 决策

- 靠软件启停时占用的变化认占用者，不用注入加模拟按键（用户选定）。后者当场能查，但要注入其他进程，容易被安全软件拦，还会误触发功能。代价是 aineo 打开之前就在运行的软件，要等它退出一次才认得出。
- 试注册的瞬间，别的软件恰好注册同一组合会失败。单个组合只占几十微秒，接受这个风险，并且不常驻高频扫描。

## 术语

| 术语 | 含义 | 代码里叫 | 别名 / 不要说 |
|---|---|---|---|
| 占用者 | 正占着某个全局快捷键的软件，可能是确定的一个，也可能是几个候选 | `owner` | |

## 验收

场景测试全绿，门禁通过（由主会话跑）。真机由主会话验证能认出一个外部软件，并看后台占用的 CPU。
