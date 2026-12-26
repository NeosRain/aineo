# tray-groups：托盘右键菜单按分组收进二级子菜单，悬停提示反映运行和更新状态

用户已批准，直接开工。上一单 #017（设置默认值）的 `effective()` 设计把「没写进文件」和「写了但类型不对」清楚分开，这次托盘要读同一份 `settings::describe_with_host`，省了不少事。

## 背景

现在 `crates/aineo-core/src/tray.rs` 的 `append_features()` 把一个软件的所有开关、设置、操作平铺成一层列表，不看清单里的 `group` 字段（这个字段已经在 #017 前后的真机清单分组工作里写进了 autodarkmode/snowshot/hotkeyhint/memreduct 四个软件，详情页已经按它分卡片，见 `docs/glossary.md` 的「分组」词条）。hotkeyhint 右键子菜单现在是 21 项平铺一层。

用户提了「小托盘也优化一下 UI 和易用度」，当面问清楚是三件事：子菜单太长不分组、图标不反映状态、菜单项文字排版。出了三个样图方案（`work/mockup-tray/mockup.png`），用户选了**方案 C**：图标像素不变（只换悬停提示文字），分组做成二级子菜单、组名前加类型符号。

## 要做

`crates/aineo-core/src/tray.rs`：
- `TrayApp.items` 的类型从 `Vec<Item>` 改成 `Vec<Entry>`，新增：
  ```rust
  pub enum Entry {
      Item(Item),
      Group { label: String, symbol: &'static str, items: Vec<Item> },
  }
  ```
  （具体 serde 标签自定，JSON 形状以下面场景的测试断言为准。）
- `menu_with_host`／`append_features`：按 toggles → configs/settings → actions 的现有遍历顺序，把每一项按它的 `group` 字段分桶；没写 `group` 的项统一归进组名「其他」。桶（含「其他」）在 `items` 里的出现顺序 = 这个组名第一次被遇到的顺序。
  - **仅当该软件至少有一项写了 `group`** 时才产生分组结构；如果全软件没有任何一项写过 `group`，`items` 保持现在这种纯平铺的 `Vec<Entry::Item>`，不额外包一层「其他」。
  - 每个 Group 的 `symbol`：看组内排在最前面那一项的种类——`Toggle` 用 `"⚡"`，`Bool`/`Select`（设置）用 `"🔧"`，`Action` 用 `"▶"`。
  - 「打开界面」「启动/停止」「打开详情」这四个固定项永远不参与分组，位置和现在一样。
- 新增 `pub fn tooltip(running: usize, updates: usize) -> String`：都为 0 时是 `"aineo"`；否则拼成 `"aineo（{running} 个运行中，{updates} 个更新）"`，只占一头时去掉对应半句（如 `"aineo（2 个运行中）"`、`"aineo（1 个更新）"`）。

`apps/desktop/src-tauri/src/tray.rs`：
- `native_menu()` 改成按 `Entry` 递归建菜单：`Entry::Item` 走原来那段 `match item.kind` 的逻辑；`Entry::Group` 建一个 `Submenu::new(app, format!("{symbol} {label}"), true)`，组内项复用同一段逻辑。
- `setup()`/`refresh()` 里，统计 `tray::menu()` 返回的 apps 中 `.running` 为真的个数，和现有 `update_label()` 背后那个更新数一起传给 `tray::tooltip()`，结果用 `icon.set_tooltip(Some(text))` 设上去。

## 不做

- 不改图标像素、不加新图标资源文件（方案 C 的取舍就是图标不动）。
- 不改左键点击行为（还是打开主窗口）。
- 不改菜单里「有 N 个更新」这一条本身的文案和位置。
- `aineo tray`（CLI）和 MCP 的 `get_tray` 都是直接序列化 `tray::menu()` 的结果，JSON 形状跟着 `Entry` 的改动自然变化，不用额外写字段兼容老格式。

## 场景清单

场景 1：hotkeyhint 清单里「提示方式」组的 6 项都写了 `group = "提示方式"`，读托盘菜单时这 6 项被收进一个名叫「提示方式」的分组里，不再平铺在子菜单顶层。
测试：`tray::tests::按组收进同一个分组`

场景 2：hotkeyhint 清单里 `enabled`（运行并开机自启）、`visible`（总开关）这些没写 `group` 的项，被统一收进名叫「其他」的分组。
测试：`tray::tests::未分组项归入其他分组`

场景 3：一个软件同时有「其他」和两个已分组的组，这些组在 `items` 里的顺序按它们第一次出现的位置排，不按组名字母/拼音排序。
测试：`tray::tests::分组顺序按首次出现排列`

场景 4：一个软件所有项都没写过 `group`（比如 shiye 现在的清单），托盘菜单里 `items` 保持原来那种平铺列表，不出现任何分组、也不出现「其他」。
测试：`tray::tests::全无分组时菜单保持扁平`

场景 5：一个分组里排在最前面的是开关类型的项，这个分组标题带 `"⚡"`；排最前面的是设置（开关式或下拉式），带 `"🔧"`；排最前面的是操作，带 `"▶"`。
测试：`tray::tests::分组符号按组内首项类型选`

场景 6：「打开界面」「启动/停止」「打开详情」这四个固定项永远不参与分组，始终紧贴在菜单最前/最后，和现在位置一样。
测试：`tray::tests::固定项不参与分组`

场景 7：没有软件在运行、也没有更新时，悬停提示是 `"aineo"`；2 个运行中、1 个更新时是 `"aineo（2 个运行中，1 个更新）"`；只运行没更新时是 `"aineo（2 个运行中）"`；只更新没运行时是 `"aineo（1 个更新）"`。
测试：`tray::tests::悬停提示按运行和更新数拼文字`

## 决策

- 「全无分组保持扁平」「symbol 按组内首项类型」「其他组归一个口袋」：都是和用户当面确认的，样图 `work/mockup-tray/mockup.png` 方案 C 的延伸规则，样图本身没画全这几条细节，以这里的文字为准。
- 为什么不做图标角标/圆点（样图方案 A/B）：用户权衡后选了改动最小、最稳妥的方案 C，取舍写在样图的「取舍」说明里。

## 验收

场景清单全部测试变绿 + 门禁（`cargo xtask gate`）。
