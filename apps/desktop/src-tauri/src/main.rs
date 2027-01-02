//! NeoFlow 桌面界面入口。界面只调用 neoflow-core，和 CLI、MCP 走同一套逻辑。

mod api;
mod connections;
mod tray;

use api::SourceLocation;
use neoflow_core::{
    action, activity, android, catalog, folders,
    home::Home,
    hotkeys,
    install::InstallOptions,
    migrate, prefs, profile, projects,
    registry::{self, RegisterOptions},
    self_update, settings, toggle, updates,
};
use projects::experience;
use std::sync::Mutex;
use std::{env, path::PathBuf};
use tauri::{Emitter, Manager, State};

type PendingLinks = Mutex<Option<Vec<serde_json::Value>>>;

fn incoming(args: impl Iterator<Item = String>) -> Option<serde_json::Value> {
    args.into_iter().find(|s| s.starts_with("aineo:")).map(|s| {
        match neoflow_core::link::parse(&s) {
            Ok(link) => serde_json::json!(link),
            Err(_) => serde_json::json!({"kind":"invalid"}),
        }
    })
}

#[tauri::command]
async fn open_project(home: State<'_, Home>, id: String) -> Result<(), String> {
    blocking(home, move |h| {
        let project = projects::load(h)
            .map_err(|e| e.to_string())?
            .projects
            .into_iter()
            .find(|p| p.id == id)
            .ok_or("找不到项目")?;
        let dir = registry::canonicalize(&project.path).map_err(|e| e.to_string())?;
        if dir != project.path || !dir.is_dir() {
            return Err("项目目录已变化，请核对路径".into());
        }
        tauri_plugin_opener::open_path(&dir, None::<&str>).map_err(|e| e.to_string())
    })
    .await
}

#[tauri::command]
async fn android_agent(
    home: State<'_, Home>,
    project: String,
    platform: android::Platform,
    delivery: Option<serde_json::Value>,
) -> Result<serde_json::Value, String> {
    blocking(home, move |h| {
        android::agent(h, project, platform, delivery)
    })
    .await
}

use android::stream::Streams;

#[tauri::command]
async fn android_stream_start(
    home: State<'_, Home>,
    streams: State<'_, Streams>,
    target: android::Target,
    id: String,
) -> Result<(), String> {
    let streams = streams.inner().clone();
    blocking(home, move |h| streams.start(h, target, id)).await
}

#[tauri::command]
async fn android_stream_read(
    streams: State<'_, Streams>,
    id: String,
) -> Result<tauri::ipc::Response, String> {
    let streams = streams.inner().clone();
    tauri::async_runtime::spawn_blocking(move || streams.read(&id).map(tauri::ipc::Response::new))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn android_stream_write(
    streams: State<'_, Streams>,
    id: String,
    data: Vec<u8>,
) -> Result<(), String> {
    let streams = streams.inner().clone();
    tauri::async_runtime::spawn_blocking(move || streams.write(&id, &data))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn android_stream_stop(streams: State<'_, Streams>, id: String) -> Result<(), String> {
    let streams = streams.inner().clone();
    tauri::async_runtime::spawn_blocking(move || streams.stop(&id))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn android_devices(home: State<'_, Home>) -> Result<Vec<android::Device>, String> {
    blocking(home, |_| android::devices()).await
}

#[tauri::command]
async fn android_frame(
    home: State<'_, Home>,
    target: android::Target,
) -> Result<tauri::ipc::Response, String> {
    blocking(home, move |_| {
        android::frame(target).map(tauri::ipc::Response::new)
    })
    .await
}

#[tauri::command]
async fn android_input(
    home: State<'_, Home>,
    target: android::Target,
    action: android::Input,
) -> Result<(), String> {
    blocking(home, move |_| android::input(target, action)).await
}

#[tauri::command]
async fn project_skills(
    home: State<'_, Home>,
    project: String,
    fill_revision: Option<u64>,
) -> Result<projects::SkillReport, String> {
    blocking(home, move |h| {
        match fill_revision {
            Some(revision) => projects::fill_skills(h, &project, revision),
            None => projects::check_skills(h, &project),
        }
        .map_err(|e| e.to_string())
    })
    .await
}

#[tauri::command]
async fn experience_search(
    home: State<'_, Home>,
    query: String,
) -> Result<Vec<experience::Item>, String> {
    blocking(home, move |h| {
        experience::search(h, &query).map_err(|e| e.to_string())
    })
    .await
}
#[tauri::command]
async fn experience_save(
    home: State<'_, Home>,
    draft: experience::Draft,
    pictures: Vec<String>,
) -> Result<experience::Item, String> {
    blocking(home, move |h| {
        experience::save(h, draft, pictures).map_err(|e| e.to_string())
    })
    .await
}
#[tauri::command]
async fn experience_detail(home: State<'_, Home>, id: String) -> Result<serde_json::Value, String> {
    blocking(home, move |h| {
        let item = experience::get(h, &id).map_err(|e| e.to_string())?;
        let (pictures, image_error) = match experience::images(h, &id) {
            Ok(p) => (p, None),
            Err(e) => (vec![], Some(e.to_string())),
        };
        let trace = experience::trace(h, &id).unwrap_or_else(|e| format!("提交查询失败：{e}"));
        Ok(serde_json::json!({
            "item": item, "pictures": pictures, "imageError": image_error, "trace": trace
        }))
    })
    .await
}
#[tauri::command]
async fn experience_approve(
    home: State<'_, Home>,
    id: String,
    approved: bool,
) -> Result<experience::Item, String> {
    blocking(home, move |h| {
        experience::approve(h, &id, approved).map_err(|e| e.to_string())
    })
    .await
}
#[tauri::command]
async fn experience_record(
    home: State<'_, Home>,
    event: experience::Reuse,
) -> Result<experience::Item, String> {
    blocking(home, move |h| {
        experience::record(h, event).map_err(|e| e.to_string())
    })
    .await
}
#[tauri::command]
async fn discover_tools(home: State<'_, Home>) -> Result<projects::Discovery, String> {
    blocking(home, |h| projects::discover(h).map_err(|e| e.to_string())).await
}

#[tauri::command]
async fn project_board(home: State<'_, Home>) -> Result<projects::Board, String> {
    blocking(home, |h| projects::load(h).map_err(|e| e.to_string())).await
}

#[tauri::command]
async fn project_git(
    home: State<'_, Home>,
    project: Option<String>,
) -> Result<Vec<projects::GitRow>, String> {
    blocking(home, move |h| {
        projects::load(h)
            .map(|b| b.git_overview(project.as_deref()))
            .map_err(|e| e.to_string())
    })
    .await
}

#[tauri::command]
async fn project_commits(
    home: State<'_, Home>,
    ids: Vec<String>,
) -> Result<serde_json::Value, String> {
    blocking(home, move |h| {
        let board = projects::load(h).map_err(|e| e.to_string())?;
        let mut rows = serde_json::Map::new();
        for p in board.projects.iter().filter(|p| ids.contains(&p.id)) {
            let value = match p.latest_commit() {
                Ok(summary) => serde_json::json!({ "summary": summary }),
                Err(e) => serde_json::json!({ "error": e.to_string() }),
            };
            rows.insert(p.id.clone(), value);
        }
        Ok(serde_json::Value::Object(rows))
    })
    .await
}

#[tauri::command]
async fn edit_projects(
    home: State<'_, Home>,
    revision: u64,
    change: projects::Edit,
) -> Result<projects::Board, String> {
    blocking(home, move |h| {
        projects::edit(h, Some(revision), change).map_err(|e| e.to_string())
    })
    .await
}

#[tauri::command]
async fn borrow_device(
    home: State<'_, Home>,
    project: String,
    resource: String,
) -> Result<projects::Lease, String> {
    blocking(home, move |h| {
        projects::borrow(h, &project, &resource, &format!("desktop-{project}"))
            .map_err(|e| e.to_string())
    })
    .await
}

#[tauri::command]
async fn release_device(
    home: State<'_, Home>,
    ticket: String,
    owner: String,
) -> Result<(), String> {
    blocking(home, move |h| {
        projects::release(h, &ticket, &owner).map_err(|e| e.to_string())
    })
    .await
}

#[tauri::command]
async fn project_progress(
    home: State<'_, Home>,
) -> Result<Vec<neoflow_core::messages::Progress>, String> {
    blocking(home, |h| neoflow_core::messages::progress(h, None, None)).await
}

#[tauri::command]
async fn message_center(
    home: State<'_, Home>,
    request: serde_json::Value,
) -> Result<serde_json::Value, String> {
    match request["op"].as_str() {
        Some("overview") => blocking(home, neoflow_core::messages::overview).await,
        Some("bind" | "unbind" | "answer" | "direct" | "retry") => {
            blocking(home, move |home| {
                neoflow_core::messages::dispatch(home, request)
            })
            .await
        }
        _ => Err("桌面端无法执行该消息操作".into()),
    }
}

// 前端先订阅 link 再取走队列，之后的链接才走事件。
#[tauri::command]
fn take_pending_link(links: State<'_, PendingLinks>) -> Result<Vec<serde_json::Value>, String> {
    Ok(links
        .lock()
        .map_err(|_| "读取待处理的 aineo 链接失败")?
        .take()
        .unwrap_or_default())
}

#[tauri::command]
fn home_dir(home: State<'_, Home>) -> PathBuf {
    home.root.clone()
}

async fn blocking<T: Send + 'static>(
    home: State<'_, Home>,
    task: impl FnOnce(&Home) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    let home = home.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        activity::with_actor("界面".into(), || task(&home))
    })
    .await
    .map_err(|e| format!("后台任务失败：{e}"))?
}

// 只接受系统拖入事件中的文件，不提供按任意路径读取文件的前端命令。
fn window_event(window: &tauri::Window, event: &tauri::WindowEvent) {
    tray::window_event(window, event);
    if let tauri::WindowEvent::DragDrop(tauri::DragDropEvent::Drop { paths, .. }) = event
        && let Some(path) = paths.iter().find(|p| {
            p.extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("aineo-profile"))
        })
    {
        let result = std::fs::read_to_string(path)
            .map_err(|e| format!("无法读取方案「{}」：{e}", path.display()));
        if let Err(e) = window.emit("profile-drop", result) {
            eprintln!("发送拖入的配置方案失败：{e}")
        }
    }
}

#[tauri::command]
async fn profile_export(
    home: State<'_, Home>,
    id: String,
    name: String,
    description: String,
    pick: Option<Vec<String>>,
) -> Result<String, String> {
    blocking(home, move |h| {
        profile::export(h, &id, &name, &description, pick).map_err(|e| e.to_string())
    })
    .await
}
#[tauri::command]
async fn profile_last(home: State<'_, Home>, id: String) -> Result<Option<String>, String> {
    blocking(home, move |h| {
        profile::last(h, &id).map_err(|e| e.to_string())
    })
    .await
}
#[tauri::command]
async fn profile_list(
    home: State<'_, Home>,
    id: String,
) -> Result<Vec<catalog::ProfileRef>, String> {
    blocking(home, move |h| {
        catalog::profiles(h, &id).map_err(|e| e.to_string())
    })
    .await
}
#[tauri::command]
async fn profile_download(
    home: State<'_, Home>,
    id: String,
    file: String,
) -> Result<String, String> {
    blocking(home, move |h| {
        catalog::profile(h, &id, &file)
            .and_then(|p| p.to_text())
            .map_err(|e| e.to_string())
    })
    .await
}
#[tauri::command]
async fn profile_preview(
    home: State<'_, Home>,
    id: Option<String>,
    text: String,
) -> Result<serde_json::Value, String> {
    blocking(home, move |h| {
        let p = profile::parse(&text).map_err(|e| e.to_string())?;
        let id = id.as_deref().unwrap_or(&p.app);
        match profile::preview(h, id, &p) {
            Ok(rows) => Ok(serde_json::json!({
                "id": id, "app": p.app, "name": p.name,
                "description": p.description, "rows": rows
            })),
            Err(registry::Error::Missing(_)) => Ok(serde_json::json!({
                "app": p.app, "name": p.name, "candidates": profile::candidates(h, &p)
            })),
            Err(e) => Err(e.to_string()),
        }
    })
    .await
}
#[tauri::command]
async fn profile_apply(
    home: State<'_, Home>,
    id: String,
    text: String,
) -> Result<profile::Applied, String> {
    blocking(home, move |h| {
        profile::parse(&text)
            .and_then(|p| profile::apply(h, &id, &p))
            .map_err(|e| e.to_string())
    })
    .await
}
#[tauri::command]
async fn profile_undo(home: State<'_, Home>, id: String) -> Result<(), String> {
    blocking(home, move |h| {
        profile::undo(h, &id).map_err(|e| e.to_string())
    })
    .await
}

#[tauri::command]
async fn catalog_list(home: State<'_, Home>, refresh: bool) -> Result<catalog::Listing, String> {
    blocking(home, move |h| {
        catalog::local_list(h, refresh).map_err(|e| e.to_string())
    })
    .await
}

#[tauri::command]
async fn catalog_update_available(home: State<'_, Home>, id: String) -> Result<bool, String> {
    blocking(home, move |h| Ok(catalog::update_available(h, &id))).await
}

#[tauri::command]
async fn catalog_install(
    home: State<'_, Home>,
    id: String,
    repo: String,
    manifest_sha256: String,
) -> Result<(), String> {
    blocking(home, move |h| {
        let result = catalog::install_selected(h, &id, Some((&repo, &manifest_sha256)));
        activity::record_app(h, Some(id), "install", result)
            .map(|_| ())
            .map_err(|e| e.to_string())
    })
    .await
}

#[tauri::command]
async fn set_catalog_url(
    home: State<'_, Home>,
    catalog_url: String,
) -> Result<prefs::Prefs, String> {
    blocking(home, move |h| {
        prefs::set_catalog_url(h, &catalog_url).map_err(|e| e.to_string())
    })
    .await
}

#[tauri::command]
async fn activity_page(
    home: State<'_, Home>,
    filter: activity::Filter,
) -> Result<activity::Page, String> {
    blocking(home, move |h| {
        activity::query(h, filter).map_err(|e| e.to_string())
    })
    .await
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
async fn plan_migration(
    home: State<'_, Home>,
    id: String,
) -> Result<migrate::MigrationPlan, String> {
    blocking(home, move |h| {
        migrate::plan(h, &id).map_err(|e| e.to_string())
    })
    .await
}
#[tauri::command]
async fn migrate_app(home: State<'_, Home>, id: String) -> Result<migrate::MigrationPlan, String> {
    blocking(home, move |h| {
        activity::record_result(h, &id, "migrate_app", migrate::run(h, &id))
            .map_err(|e| e.to_string())
    })
    .await
}
#[tauri::command]
async fn restore_migration(home: State<'_, Home>, id: String) -> Result<(), String> {
    blocking(home, move |h| {
        activity::record_result(h, &id, "restore_migration", migrate::restore(h, &id))
            .map_err(|e| e.to_string())
    })
    .await
}
#[tauri::command]
async fn remove_old(home: State<'_, Home>, id: String) -> Result<(), String> {
    blocking(home, move |h| {
        migrate::remove_old(h, &id).map_err(|e| e.to_string())
    })
    .await
}
#[tauri::command]
async fn teardown(home: State<'_, Home>, restore: bool) -> Result<Option<PathBuf>, String> {
    blocking(home, move |h| {
        migrate::teardown(h, restore).map_err(|e| e.to_string())
    })
    .await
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
async fn check_updates(
    app: tauri::AppHandle,
    home: State<'_, Home>,
    refresh: bool,
) -> Result<updates::Report, String> {
    let report = blocking(home, move |home| {
        if !refresh
            && !prefs::load(home)
                .map_err(|e| e.to_string())?
                .auto_update_check
        {
            return updates::cached(home).map_err(|e| e.to_string());
        }
        updates::check(home, refresh).map_err(|e| e.to_string())
    })
    .await?;
    tray::refresh(&app);
    Ok(report)
}

#[tauri::command]
async fn set_auto_update_check(
    home: State<'_, Home>,
    auto_update_check: bool,
) -> Result<prefs::Prefs, String> {
    blocking(home, move |home| {
        prefs::set_auto_update_check(home, auto_update_check).map_err(|e| e.to_string())
    })
    .await
}

#[tauri::command]
async fn take_update_result(home: State<'_, Home>) -> Result<Option<self_update::Outcome>, String> {
    blocking(home, |home| {
        self_update::take_result(home).map_err(|e| e.to_string())
    })
    .await
}

#[tauri::command]
async fn start_self_update(app: tauri::AppHandle, home: State<'_, Home>) -> Result<(), String> {
    blocking(home, |home| {
        self_update::start(home, true).map_err(|e| e.to_string())
    })
    .await?;
    app.exit(0);
    Ok(())
}

#[tauri::command]
async fn update(app: tauri::AppHandle, home: State<'_, Home>, id: String) -> Result<bool, String> {
    let updated = blocking(home, move |home| api::update(home, &id)).await?;
    tray::refresh(&app);
    Ok(updated)
}

#[tauri::command]
async fn uninstall(home: State<'_, Home>, id: String, purge: bool) -> Result<(), String> {
    blocking(home, move |home| api::uninstall(home, &id, purge)).await
}

#[tauri::command]
async fn app_settings(home: State<'_, Home>, id: String) -> Result<settings::AppSettings, String> {
    blocking(home, move |home| api::app_settings(home, &id)).await
}

#[tauri::command]
async fn set_setting(
    home: State<'_, Home>,
    id: String,
    key: String,
    value: serde_json::Value,
) -> Result<settings::SetOutcome, String> {
    blocking(home, move |home| api::set_setting(home, &id, &key, value)).await
}

#[tauri::command]
async fn read_config(home: State<'_, Home>, id: String, key: String) -> Result<String, String> {
    blocking(home, move |home| api::read_config(home, &id, &key)).await
}

#[tauri::command]
async fn write_config(
    home: State<'_, Home>,
    id: String,
    key: String,
    text: String,
) -> Result<settings::SetOutcome, String> {
    blocking(home, move |home| api::write_config(home, &id, &key, &text)).await
}

#[tauri::command]
async fn list_backups(
    home: State<'_, Home>,
    id: String,
    key: String,
) -> Result<Vec<api::BackupView>, String> {
    blocking(home, move |home| api::list_backups(home, &id, &key)).await
}

#[tauri::command]
async fn restore_backup(
    home: State<'_, Home>,
    id: String,
    key: String,
    name: String,
) -> Result<settings::SetOutcome, String> {
    blocking(home, move |home| {
        api::restore_backup(home, &id, &key, &name)
    })
    .await
}

#[tauri::command]
async fn set_toggle(
    home: State<'_, Home>,
    id: String,
    key: String,
    on: bool,
) -> Result<toggle::ToggleView, serde_json::Value> {
    blocking(home, move |home| Ok(api::set_toggle(home, &id, &key, on)))
        .await?
        .map_err(|e| match e {
            registry::Error::NeedsTakeover => {
                serde_json::json!({"kind":"NeedsTakeover","message":e.to_string()})
            }
            _ => e.to_string().into(),
        })
}

#[tauri::command]
async fn takeover(home: State<'_, Home>, id: String, key: String) -> Result<(), String> {
    blocking(home, move |home| {
        toggle::takeover_toggle(home, &id, &key).map_err(|e| format!("软件「{id}」：{e}"))
    })
    .await
}

#[tauri::command]
async fn run_action(
    home: State<'_, Home>,
    id: String,
    key: String,
) -> Result<action::ActionOutcome, String> {
    blocking(home, move |home| api::run_action(home, &id, &key)).await
}

#[tauri::command]
async fn hotkeys_overview(home: State<'_, Home>) -> Result<hotkeys::Overview, String> {
    blocking(home, |home| Ok(api::hotkeys_overview(home))).await
}

#[tauri::command]
async fn hotkeys_check(
    home: State<'_, Home>,
    id: String,
    key: String,
    combos: Vec<hotkeys::Combo>,
) -> Result<Vec<hotkeys::Row>, String> {
    blocking(home, move |home| {
        api::hotkeys_check(home, &id, &key, &combos)
    })
    .await
}

#[tauri::command]
async fn hotkeys_assign(
    home: State<'_, Home>,
    id: String,
    key: String,
    combos: Vec<hotkeys::Combo>,
    clear: Vec<hotkeys::Combo>,
) -> Result<Vec<String>, String> {
    blocking(home, move |home| {
        api::hotkeys_assign(home, &id, &key, &combos, &clear)
    })
    .await
}

#[tauri::command]
async fn get_prefs(home: State<'_, Home>) -> Result<prefs::Prefs, String> {
    blocking(home, api::get_prefs).await
}

#[tauri::command]
async fn set_theme(home: State<'_, Home>, theme: String) -> Result<prefs::Prefs, String> {
    blocking(home, move |home| {
        prefs::set_theme(home, &theme).map_err(|e| e.to_string())
    })
    .await
}

#[tauri::command]
async fn set_prefs(home: State<'_, Home>, backup_keep: usize) -> Result<prefs::Prefs, String> {
    blocking(home, move |home| api::set_prefs(home, backup_keep)).await
}

#[tauri::command]
async fn open_home(home: State<'_, Home>) -> Result<(), String> {
    blocking(home, |home| {
        let dir = registry::canonicalize(&home.root)
            .map_err(|e| format!("无法访问根目录「{}」：{e}", home.root.display()))?;
        if !dir.is_dir() {
            return Err(format!("根目录不是文件夹：「{}」", dir.display()));
        }
        tauri_plugin_opener::open_path(&dir, None::<&str>)
            .map_err(|e| format!("无法打开根目录「{}」：{e}", dir.display()))
    })
    .await
}

#[tauri::command]
async fn set_category(
    home: State<'_, Home>,
    id: String,
    category: Option<String>,
) -> Result<(), String> {
    blocking(home, move |h| {
        activity::record_result(
            h,
            &id,
            "set_category",
            registry::set_category(h, &id, category),
        )
        .map_err(|e| e.to_string())
    })
    .await
}
#[tauri::command]
async fn set_tags(home: State<'_, Home>, id: String, tags: Vec<String>) -> Result<(), String> {
    blocking(home, move |h| {
        activity::record_result(h, &id, "set_tags", registry::set_tags(h, &id, tags))
            .map_err(|e| e.to_string())
    })
    .await
}
#[tauri::command]
async fn get_folders(home: State<'_, Home>) -> Result<Vec<folders::Folder>, String> {
    blocking(home, |h| folders::load(h).map_err(|e| e.to_string())).await
}

#[tauri::command]
async fn edit_folders(
    home: State<'_, Home>,
    change: folders::Edit,
) -> Result<Vec<folders::Folder>, String> {
    blocking(home, move |h| {
        folders::edit(h, change).map_err(|e| e.to_string())
    })
    .await
}

#[tauri::command]
async fn edit_categories(
    home: State<'_, Home>,
    action: String,
    name: String,
    new_name: Option<String>,
    to: Option<usize>,
) -> Result<prefs::Prefs, String> {
    blocking(home, move |h| {
        match action.as_str() {
            "add" => prefs::add_category(h, &name),
            "remove" => prefs::remove_category(h, &name),
            "rename" => {
                prefs::rename_category(h, &name, new_name.as_deref().ok_or("缺少分类新名称")?)
            }
            "move" => prefs::move_category(h, &name, to.ok_or("缺少分类位置")?),
            _ => return Err("未知分类操作".into()),
        }
        .map_err(|e| e.to_string())
    })
    .await
}
#[tauri::command]
async fn open_ui(home: State<'_, Home>, id: String) -> Result<(), String> {
    blocking(home, move |h| api::open_ui(h, &id)).await
}
#[tauri::command]
fn open_homepage(home: State<'_, Home>, id: String) -> Result<(), String> {
    let app = registry::info(&home, &id).map_err(|e| e.to_string())?;
    let raw = app
        .manifest
        .homepage
        .ok_or_else(|| format!("软件「{id}」没有主页"))?;
    let url = tauri::Url::parse(&raw).map_err(|e| format!("软件「{id}」主页无效：{e}"))?;
    if !matches!(url.scheme(), "http" | "https") || !url.has_host() {
        return Err(format!("软件「{id}」主页仅支持 HTTP 或 HTTPS"));
    }
    tauri_plugin_opener::open_url(url.as_str(), None::<&str>)
        .map_err(|e| format!("无法打开软件「{id}」主页：{e}"))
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
            let dir = registry::canonicalize(&path)
                .map_err(|e| format!("无法访问软件「{id}」的文件夹「{}」：{e}", path.display()))?;
            if !dir.is_dir()
                || (matches!(app.manifest.source, neoflow_core::manifest::Source::Copy)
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

fn should_show(args: &[String]) -> bool {
    !args.iter().any(|arg| arg == "--tray")
}

pub fn main() {
    let exe = env::current_exe().expect("无法获取 NeoFlow 程序路径");
    let home = Home::from_env(&exe);
    let mut args = env::args_os().skip(1);
    if args.next().as_deref() == Some(std::ffi::OsStr::new("elevated")) {
        let Some(file) = args.next() else {
            std::process::exit(1)
        };
        if let Err(e) = migrate::elevated(&home, &PathBuf::from(file)) {
            eprintln!("{e}");
            std::process::exit(1);
        }
        return;
    }
    let first = incoming(
        env::args_os()
            .skip(1)
            .map(|s| s.to_string_lossy().into_owned()),
    );
    tauri::Builder::default()
        .manage(PendingLinks::new(Some(first.into_iter().collect())))
        // 单实例插件必须最先注册，避免第二个实例初始化其他插件。
        .plugin(tauri_plugin_single_instance::init(|app, args, _| {
            if should_show(&args)
                && let Err(e) = tray::show(app)
            {
                eprintln!("再次启动 NeoFlow 时唤起主窗口失败：{e}");
            }
            if let Some(link) = incoming(args.into_iter()) {
                let links = app.state::<PendingLinks>();
                match links.lock() {
                    Ok(mut state) => {
                        if let Some(queue) = state.as_mut() {
                            queue.push(link);
                            return;
                        }
                    }
                    Err(e) => eprintln!("缓存 aineo 链接失败：{e}"),
                }
                if let Err(e) = app.emit("link", link) {
                    eprintln!("发送 aineo 链接失败：{e}");
                }
            }
        }))
        .manage(home)
        .manage(Streams::default())
        .setup(move |app| {
            #[cfg(windows)]
            if let Err(e) = neoflow_core::setup::ensure_protocol(&exe) {
                eprintln!("登记 aineo 链接失败：{e}");
            }
            neoflow_core::hotkeys::watch(app.state::<Home>().inner().clone());
            tray::setup(app)
        })
        .on_window_event(window_event)
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            message_center,
            profile_export,
            profile_last,
            profile_list,
            profile_download,
            profile_preview,
            profile_apply,
            profile_undo,
            take_pending_link,
            check_updates,
            set_auto_update_check,
            take_update_result,
            start_self_update,
            home_dir,
            activity_page,
            catalog_list,
            catalog_update_available,
            catalog_install,
            set_catalog_url,
            tray::set_tray_prefs,
            tray::fold_status,
            tray::set_fold,
            connections::list_connections,
            connections::add_connection,
            connections::update_connection,
            connections::remove_connection,
            connections::set_connection_key,
            connections::set_default_connection,
            connections::test_connection,
            connections::app_connection,
            connections::set_app_connection,
            plan_migration,
            migrate_app,
            restore_migration,
            remove_old,
            teardown,
            open_home,
            app_settings,
            set_setting,
            read_config,
            write_config,
            list_backups,
            restore_backup,
            set_toggle,
            takeover,
            run_action,
            hotkeys_overview,
            hotkeys_check,
            hotkeys_assign,
            get_prefs,
            set_prefs,
            set_theme,
            set_category,
            set_tags,
            open_project,
            android_stream_start,
            android_stream_read,
            android_stream_write,
            android_stream_stop,
            android_devices,
            android_agent,
            android_frame,
            android_input,
            project_skills,
            discover_tools,
            experience_search,
            experience_detail,
            experience_save,
            experience_approve,
            experience_record,
            project_board,
            project_git,
            project_commits,
            edit_projects,
            borrow_device,
            release_device,
            project_progress,
            get_folders,
            edit_folders,
            edit_categories,
            open_homepage,
            open_ui,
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
        .expect("启动 NeoFlow 界面失败");
}

#[cfg(test)]
mod tests {
    use super::should_show;

    #[test]
    fn 再次启动是否唤起窗口() {
        // 场景：再次启动时，无参数或只带文件路径应唤起窗口，含 --tray 时不唤起（issue #009）
        assert!(should_show(&[]));
        assert!(should_show(&["目录/--tray.txt".into()]));
        assert!(!should_show(&["--tray".into()]));
        assert!(!should_show(&["文件.txt".into(), "--tray".into()]));
    }
}
