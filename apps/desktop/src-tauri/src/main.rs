//! aineo 桌面界面入口。界面只调用 aineo-core，和 CLI、MCP 走同一套逻辑。
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .run(tauri::generate_context!())
        .expect("启动 aineo 界面失败");
}
