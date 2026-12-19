//! aineo 桌面界面入口。界面只调用 aineo-core，和 CLI、MCP 走同一套逻辑。
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod api;

use aineo_core::{
    home::{Home, resolve_home},
    install::InstallOptions,
    registry::{self, RegisterOptions},
};
use api::SourceLocation;
use std::{env, path::PathBuf};
use tauri::State;

#[tauri::command]
fn home_dir(home: State<'_, Home>) -> PathBuf {
    home.root.clone()
}

async fn blocking<T: Send + 'static>(
    home: State<'_, Home>,
    task: impl FnOnce(&Home) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    let home = home.inner().clone();
    tauri::async_runtime::spawn_blocking(move || task(&home))
        .await
        .map_err(|e| format!("后台任务失败：{e}"))?
}

#[tauri::command]
async fn list(home: State<'_, Home>) -> Result<api::ListView, String> {
    blocking(home, |home| Ok(api::list(home))).await
}

#[tauri::command]
async fn detail(home: State<'_, Home>, id: String) -> Result<api::AppDetail, String> {
    blocking(home, move |home| api::detail(home, &id)).await
}

#[tauri::command]
async fn launch(home: State<'_, Home>, id: String) -> Result<(), String> {
    blocking(home, move |home| api::launch(home, &id)).await
}

#[tauri::command]
async fn stop(home: State<'_, Home>, id: String) -> Result<(), String> {
    blocking(home, move |home| api::stop(home, &id)).await
}

#[tauri::command]
async fn register(
    home: State<'_, Home>,
    path: PathBuf,
    id: Option<String>,
    entry: Option<String>,
    copy: bool,
) -> Result<(), String> {
    blocking(home, move |home| {
        api::register(home, &path, RegisterOptions { id, entry, copy })
    })
    .await
}

#[tauri::command]
async fn install(
    home: State<'_, Home>,
    repo: String,
    id: Option<String>,
    asset: Option<String>,
    entry: Option<String>,
    no_verify: bool,
) -> Result<(), String> {
    blocking(home, move |home| {
        api::install(
            home,
            &repo,
            InstallOptions {
                id,
                entry,
                asset,
                no_verify,
            },
        )
    })
    .await
}

#[tauri::command]
async fn update(home: State<'_, Home>, id: String) -> Result<bool, String> {
    blocking(home, move |home| api::update(home, &id)).await
}

#[tauri::command]
async fn uninstall(home: State<'_, Home>, id: String, purge: bool) -> Result<(), String> {
    blocking(home, move |home| api::uninstall(home, &id, purge)).await
}

// 从已登记的软件解析目标，前端不能指定任意文件或协议。
#[tauri::command]
fn open_location(home: State<'_, Home>, id: String, source: bool) -> Result<(), String> {
    let app = registry::info(&home, &id).map_err(|e| e.to_string())?;
    let target = if source {
        api::source_location(&app.dir, &app.manifest.source)
    } else {
        SourceLocation::Folder(app.dir.clone())
    };
    match target {
        SourceLocation::Url(url) => {
            let url =
                tauri::Url::parse(&url).map_err(|e| format!("软件「{id}」的源码网址无效：{e}"))?;
            if url.scheme() != "https" || url.host_str() != Some("github.com") {
                return Err(format!("软件「{id}」的源码仅支持 GitHub HTTPS 网址"));
            }
            tauri_plugin_opener::open_url(url.as_str(), None::<&str>)
                .map_err(|e| format!("无法打开软件「{id}」的源码网址：{e}"))
        }
        SourceLocation::Folder(path) => {
            let dir = path
                .canonicalize()
                .map_err(|e| format!("无法访问软件「{id}」的文件夹「{}」：{e}", path.display()))?;
            if !dir.is_dir()
                || (matches!(app.manifest.source, aineo_core::manifest::Source::Copy)
                    && dir != path)
            {
                return Err(format!(
                    "软件「{id}」的文件夹无效或越界：「{}」",
                    path.display()
                ));
            }
            tauri_plugin_opener::open_path(&dir, None::<&str>)
                .map_err(|e| format!("无法打开软件「{id}」的文件夹「{}」：{e}", dir.display()))
        }
    }
}

fn main() {
    let exe = env::current_exe().expect("无法获取 aineo 程序路径");
    let home = Home::new(resolve_home(env::var_os("AINEO_HOME").as_deref(), &exe));
    tauri::Builder::default()
        .manage(home)
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            home_dir,
            list,
            detail,
            launch,
            stop,
            register,
            install,
            update,
            uninstall,
            open_location
        ])
        .run(tauri::generate_context!())
        .expect("启动 aineo 界面失败");
}
