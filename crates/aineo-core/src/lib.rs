//! aineo 核心库：软件目录、清单、安装与启动。
//! CLI、MCP Server 和 GUI 都只调用这里，人和 Agent 走的是同一套逻辑。

pub mod action;
pub mod activity;
pub mod api;
pub mod backup;
pub mod catalog;
pub mod check;
#[cfg(test)]
mod fixtures;
pub mod guide;
pub mod home;
pub mod hotkeys;
pub mod id;
pub mod install;
pub mod launch;
pub mod link;
pub mod logs;
pub mod manifest;
pub mod migrate;
mod oem;
pub mod prefs;
pub mod profile;
pub mod registry;
pub mod scaffold;
pub mod self_update;
pub mod settings;
#[cfg(any(windows, test))]
pub mod setup;
pub mod toggle;
pub mod tray;
pub mod ui;
pub mod updates;

/// 当前版本号，与工作区 Cargo.toml 一致。
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 查询版本号得到工作区版本() {
        // 场景：任何时候，查询版本号，应该得到工作区 Cargo.toml 里写的版本
        assert_eq!(version(), "0.1.0");
    }
}
