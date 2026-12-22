# 013 INI 新增缺失的键时整份重写，注释和空行丢失
- 版本/设备：0.1.0 · NeosPC
- 复现：1. INI 文件里有 `; 注释` 行，目标节存在但没有某个键 2. 用 `aineo set` 写这个键
- 期望 / 实际：期望只在目标节末尾插入一行 `key=value`，其他字节不变；实际由 rust-ini 重新生成整份文件，注释、空行、原有顺序外的格式全丢
- 模块：crates/aineo-core/src/settings/document.rs `Document::edit` 的 Ini 分支
- 根因：已有键走 `replace_ini` 原文替换，缺失键回退到 `write_to_policy` 重新序列化；rust-ini 不保留注释
- 关联：yaml-config 已采用「只改原文」思路
