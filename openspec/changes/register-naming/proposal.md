# register-naming：登记时取有意义的名字和 ID

用户已批准，直接开工。前两单的边界测试补得很全（联接、并发、过期记录），这单小，但同样把边界想清楚。

## 背景（已核实的事实）

- issue #001：`aineo register D:\kaifa\projects\hotkey-hint\dist` 得到 ID 和名字都是 `dist`。`registry::register` 里 `name` 取文件夹名、`id = slugify(name)`（registry.rs 约 277、296 行）。
- 规格 registry 漏了两种情况：构建输出文件夹（dist、bin、release…）名字没有意义；文件夹名全是中文（如「语音合成」）时 `slugify` 得到空串，只能报错要 `--id`。用户的软件大量是中文名。

## 要做

在 `crates/aineo-core/src/registry.rs`（必要时 `id.rs`）：

1. **构建输出文件夹名单**（不分大小写）：`dist`、`bin`、`build`、`out`、`output`、`release`、`debug`、`publish`、`target`、`x64`、`x86`、`win64`、`win-x64`、`portable`、`app`。
2. **名字**（清单 `name`）：
   - 文件夹名不在名单里 → 文件夹名（不变）。
   - 在名单里，且入口是自动找到的唯一 exe → exe 文件名去掉扩展名（`HotkeyHint`）。
   - 在名单里，且给了 `--entry` → 往上找第一个不在名单里的文件夹名（`hotkey-hint\bin\release` → `hotkey-hint`）；一直找到盘符根都没有 → 报错提示 `--id`。
3. **ID**：给了 `--id` 用它；否则由名字生成：先把汉字转成不带声调的拼音（`pinyin` crate，`语音合成` → `yuyinhecheng`），再 `slugify`。混排时汉字转拼音、其余照旧（`AI 抠图2` → `ai-koutu2`）。生成后仍为空才报错提示 `--id`。
4. 名字保留原文（中文名照样显示中文），只有 ID 转拼音。

## 不做

改 GitHub 安装的 ID 规则（仍用仓库名）、多音字纠正、改已登记软件的 ID。

## 场景清单

- 场景 1：登记 dist 文件夹且里面只有 HotkeyHint.exe，ID 为 hotkeyhint、名字为 HotkeyHint（issue #001）→ `registry::tests::构建输出文件夹取exe名作名字`
- 场景 2：登记 `xxx\bin\release` 且给了 --entry，名字取 xxx → `registry::tests::构建输出文件夹加入口时取上级文件夹名`
- 场景 3：登记普通文件夹名，名字仍是文件夹名 → `registry::tests::普通文件夹名不受影响`
- 场景 4：登记「语音合成」文件夹，ID 为 yuyinhecheng、名字仍为「语音合成」→ `registry::tests::中文文件夹名生成拼音id`
- 场景 5：中英数字混排「AI 抠图2」，ID 为 ai-koutu2 → `id::tests::汉字转拼音后再生成id`
- 场景 6：名字里没有任何可用字符（如全是符号），登记，报错提示 --id → `registry::tests::无法生成id时提示指定`

## 依赖

主会话已加：`pinyin`（core）。

## 决策

- 名字优先保留原文、ID 才转拼音：用户看到的永远是自己起的中文名，ID 只给命令行和 Agent 用。
- 拼音不加分隔符（`yuyinhecheng`）：一个词组内的字连写更接近人的读法；词与词之间的空格照常变 `-`。
