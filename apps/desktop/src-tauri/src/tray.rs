mod hold;

use super::{Home, api, blocking, prefs, registry, toggle::SystemHost};
use aineo_core::tray::{self, Entry, Item, ItemKind, TrayApp};
use std::{
    collections::HashMap,
    sync::{
        Mutex,
        atomic::{AtomicUsize, Ordering},
    },
};
use tauri::{
    AppHandle, Emitter, Manager, State, WindowEvent,
    menu::{CheckMenuItem, Menu, MenuId, MenuItem, PredefinedMenuItem, Submenu},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};

#[tauri::command]
pub async fn set_tray_prefs(
    home: State<'_, Home>,
    close_to_tray: bool,
    start_with_windows: bool,
) -> Result<prefs::Prefs, String> {
    blocking(home, move |h| {
        let exe = std::env::current_exe().map_err(|e| format!("无法获取 aineo 程序路径：{e}"))?;
        prefs::set_tray(h, &SystemHost, &exe, close_to_tray, start_with_windows)
            .map_err(|e| e.to_string())
    })
    .await
}
#[tauri::command]
pub async fn fold_status(home: State<'_, Home>, id: String) -> Result<tray::FoldStatus, String> {
    blocking(home, move |h| {
        tray::fold_status(h, &SystemHost, &id).map_err(|e| e.to_string())
    })
    .await
}
#[tauri::command]
pub async fn set_fold(home: State<'_, Home>, id: String, on: bool) -> Result<(), String> {
    blocking(home, move |h| {
        tray::fold(h, &SystemHost, &id, on).map_err(|e| e.to_string())
    })
    .await
}

pub(super) fn show(app: &AppHandle) -> Result<(), String> {
    let window = app
        .get_webview_window("main")
        .ok_or("找不到 aineo 主窗口")?;
    window
        .show()
        .and_then(|_| window.unminimize())
        .and_then(|_| window.set_focus())
        .map_err(|e| format!("打开 aineo 失败：{e}"))
}
fn report(app: &AppHandle, error: impl std::fmt::Display) {
    eprintln!("托盘操作失败：{error}");
    if let Err(e) = show(app) {
        eprintln!("{e}");
    }
    if let Err(e) = app.emit("tray-error", error.to_string()) {
        eprintln!("发送托盘错误提示失败：{e}");
    }
}

pub fn window_event(window: &tauri::Window, event: &WindowEvent) {
    if window.label() == "main"
        && let WindowEvent::CloseRequested { api, .. } = event
    {
        match prefs::load(&window.state::<Home>()) {
            Ok(p) if !p.close_to_tray => return,
            Err(e) => {
                api.prevent_close();
                report(window.app_handle(), e);
                return;
            }
            _ => {}
        }
        api.prevent_close();
        if let Err(e) = window.hide() {
            report(window.app_handle(), e);
        }
    }
}

#[derive(Clone)]
enum Command {
    OpenUi,
    Launch,
    Stop,
    Toggle(String, bool),
    Setting(String, serde_json::Value),
    Action(String),
    Detail,
}
type Commands = HashMap<MenuId, (String, Command)>;

#[derive(Default)]
struct CommandHistory {
    current: Commands,
    previous: Commands,
}

impl CommandHistory {
    fn replace(&mut self, commands: Commands) {
        self.previous = std::mem::replace(&mut self.current, commands);
    }

    fn get(&self, id: &MenuId) -> Option<&(String, Command)> {
        self.current.get(id).or_else(|| self.previous.get(id))
    }
}

fn update_count(home: &Home) -> usize {
    match aineo_core::updates::cached(home) {
        Ok(report) => report.apps.len() + usize::from(report.aineo.is_some()),
        Err(e) => {
            eprintln!("读取托盘更新数失败：{e}");
            0
        }
    }
}

fn append_item(
    app: &AppHandle,
    sub: &Submenu<tauri::Wry>,
    software_id: &str,
    item: Item,
    commands: &mut Commands,
) -> tauri::Result<()> {
    let label = item.label.replace('&', "&&");
    let mut bind = |id: &MenuId, cmd| {
        commands.insert(id.clone(), (software_id.to_owned(), cmd));
    };
    match item.kind {
        ItemKind::Select { key, options } => {
            let choices = Submenu::new(app, label, true)?;
            for o in options {
                let child = CheckMenuItem::new(
                    app,
                    o.label.replace('&', "&&"),
                    true,
                    o.checked,
                    None::<&str>,
                )?;
                bind(child.id(), Command::Setting(key.clone(), o.value));
                choices.append(&child)?;
            }
            sub.append(&choices)?;
        }
        kind => {
            let (cmd, check) = match kind {
                ItemKind::OpenUi => (Command::OpenUi, None),
                ItemKind::Launch => (Command::Launch, None),
                ItemKind::Stop => (Command::Stop, None),
                ItemKind::Toggle { key, checked } => {
                    (Command::Toggle(key, !checked), Some(checked))
                }
                ItemKind::Bool { key, checked } => {
                    (Command::Setting(key, (!checked).into()), Some(checked))
                }
                ItemKind::Action { key } => (Command::Action(key), None),
                ItemKind::Detail => (Command::Detail, None),
                ItemKind::Select { .. } => unreachable!(),
            };
            if let Some(checked) = check {
                let child = CheckMenuItem::new(app, label, true, checked, None::<&str>)?;
                bind(child.id(), cmd);
                sub.append(&child)?;
            } else {
                let child = MenuItem::new(app, label, true, None::<&str>)?;
                bind(child.id(), cmd);
                sub.append(&child)?;
            }
        }
    }
    Ok(())
}

fn native_menu(
    app: &AppHandle,
    apps: Vec<TrayApp>,
    updates: usize,
) -> tauri::Result<(Menu<tauri::Wry>, Commands, String)> {
    let running = apps.iter().filter(|software| software.running).count();
    let tooltip = tray::tooltip(running, updates);
    let menu = Menu::new(app)?;
    let mut commands = Commands::new();
    if let Some(label) = tray::update_label(updates) {
        menu.append(&MenuItem::with_id(
            app,
            "updates",
            label,
            true,
            None::<&str>,
        )?)?;
        menu.append(&PredefinedMenuItem::separator(app)?)?;
    }
    for software in apps {
        let sub = Submenu::new(app, software.name.replace('&', "&&"), true)?;
        for entry in software.items {
            match entry {
                Entry::Item(item) => append_item(app, &sub, &software.id, item, &mut commands)?,
                Entry::Group {
                    label,
                    symbol,
                    items,
                } => {
                    let title = format!("{symbol} {}", label.replace('&', "&&"));
                    let group = Submenu::new(app, title, true)?;
                    for item in items {
                        append_item(app, &group, &software.id, item, &mut commands)?;
                    }
                    sub.append(&group)?;
                }
            }
        }
        menu.append(&sub)?;
    }
    if !commands.is_empty() {
        menu.append(&PredefinedMenuItem::separator(app)?)?;
    }
    for (id, label) in [("open", "打开 aineo"), ("exit", "退出")] {
        menu.append(&MenuItem::with_id(app, id, label, true, None::<&str>)?)?;
    }
    Ok((menu, commands, tooltip))
}

struct MenuUpdate {
    rev: usize,
    model: Vec<TrayApp>,
    updates: usize,
}

#[derive(Default)]
struct TrayState {
    hold: Mutex<hold::Hold<MenuUpdate>>,
    commands: Mutex<CommandHistory>,
    revision: AtomicUsize,
}

pub(super) fn refresh(app: &AppHandle) {
    let rev = app
        .state::<TrayState>()
        .revision
        .fetch_add(1, Ordering::Relaxed)
        + 1;
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let model = tray::menu(&app.state::<Home>());
        let updates = update_count(&app.state::<Home>());
        queue_update(
            app,
            MenuUpdate {
                rev,
                model,
                updates,
            },
        );
    });
}

fn queue_update(app: AppHandle, update: MenuUpdate) {
    let handle = app.clone();
    if let Err(e) = app.run_on_main_thread(move || {
        let ready = handle
            .state::<TrayState>()
            .hold
            .lock()
            .expect("托盘菜单锁损坏")
            .offer(update);
        if let Some(update) = ready {
            apply_update(&handle, update);
        }
    }) {
        report(&app, e);
    }
}

/// 只在主线程、菜单关着时调用。
fn apply_update(app: &AppHandle, update: MenuUpdate) {
    let state = app.state::<TrayState>();
    if state.revision.load(Ordering::Relaxed) != update.rev {
        return;
    }
    let Some(icon) = app.tray_by_id("aineo") else {
        return;
    };
    let result =
        native_menu(app, update.model, update.updates).and_then(|(menu, commands, tooltip)| {
            icon.set_menu(Some(menu))?;
            state
                .commands
                .lock()
                .expect("托盘菜单锁损坏")
                .replace(commands);
            icon.set_tooltip(Some(tooltip))
        });
    if let Err(e) = result {
        report(app, e);
    }
}

fn show_menu(icon: &tauri::tray::TrayIcon) {
    let app = icon.app_handle();
    app.state::<TrayState>()
        .hold
        .lock()
        .expect("托盘菜单锁损坏")
        .open();
    let result = icon.show_menu();
    // 菜单开着时积压的刷新，会在这里返回后先于点击消息（WM_COMMAND）执行，
    // 所以不能马上标记关闭。从别的线程排队，才会落在点击消息后面。
    let handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let app = handle.clone();
        if let Err(e) = handle.run_on_main_thread(move || {
            let pending = app
                .state::<TrayState>()
                .hold
                .lock()
                .expect("托盘菜单锁损坏")
                .close();
            if let Some(update) = pending {
                apply_update(&app, update);
            }
        }) {
            report(&handle, e);
        }
    });
    if let Err(e) = result {
        report(app, e);
    }
}

fn execute(app: &AppHandle, id: &str, cmd: Command) -> Result<(), String> {
    let home = app.state::<Home>();
    match cmd {
        Command::OpenUi => api::open_ui(&home, id)?,
        Command::Launch => api::launch(&home, id)?,
        Command::Stop => api::stop(&home, id)?,
        Command::Detail => {
            show(app)?;
            return app.emit("tray-detail", id).map_err(|e| e.to_string());
        }
        Command::Toggle(key, on) => match api::set_toggle(&home, id, &key, on) {
            Err(e @ registry::Error::NeedsTakeover) => {
                show(app)?;
                return app
                    .emit("tray-takeover", (id, key, e.to_string()))
                    .map_err(|e| e.to_string());
            }
            Err(e) => return Err(e.to_string()),
            Ok(_) => {}
        },
        Command::Setting(key, value) => {
            api::set_setting(&home, id, &key, value)?;
        }
        Command::Action(key) => {
            let result = api::run_action(&home, id, &key)?;
            if result.timed_out {
                return Err(format!("软件「{id}」操作「{key}」超时"));
            }
            if result.code != 0 {
                return Err(format!(
                    "软件「{id}」操作「{key}」失败，退出码 {}",
                    result.code
                ));
            }
        }
    }
    app.emit("tray-changed", ()).map_err(|e| e.to_string())
}

fn clicked(app: &AppHandle, event: tauri::menu::MenuEvent) {
    match event.id().as_ref() {
        "exit" => app.exit(0),
        "open" | "updates" => {
            if let Err(e) = show(app) {
                report(app, e);
            }
            refresh(app);
        }
        _ => {
            let command = app
                .state::<TrayState>()
                .commands
                .lock()
                .expect("托盘菜单锁损坏")
                .get(event.id())
                .cloned();
            if let Some((id, cmd)) = command {
                let app = app.clone();
                tauri::async_runtime::spawn_blocking(move || {
                    if let Err(e) = aineo_core::activity::with_actor("托盘".into(), || {
                        execute(&app, &id, cmd)
                    }) {
                        report(&app, e);
                    }
                    refresh(&app);
                });
            }
        }
    }
}

pub fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let (menu, commands, tooltip) = native_menu(
        app.handle(),
        tray::menu(&app.state::<Home>()),
        update_count(&app.state::<Home>()),
    )?;
    app.manage(TrayState {
        commands: Mutex::new(CommandHistory {
            current: commands,
            ..Default::default()
        }),
        ..Default::default()
    });
    let icon = TrayIconBuilder::with_id("aineo")
        .icon(app.default_window_icon().ok_or("缺少 aineo 图标")?.clone())
        .menu(&menu)
        .show_menu_on_left_click(false)
        .show_menu_on_right_click(false)
        .on_menu_event(clicked)
        .on_tray_icon_event(|icon, event| {
            let app = icon.app_handle();
            match event {
                TrayIconEvent::Enter { .. } => refresh(app),
                TrayIconEvent::Click {
                    button: MouseButton::Right,
                    button_state: MouseButtonState::Up,
                    ..
                } => show_menu(icon),
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                } => {
                    if let Err(e) = show(app) {
                        report(app, e);
                    }
                }
                _ => {}
            }
        })
        .build(app)?;
    icon.set_tooltip(Some(tooltip))?;
    let args: Vec<_> = std::env::args_os()
        .skip(1)
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    if crate::should_show(&args) {
        show(app.handle())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 换菜单后旧菜单的点击仍有效() {
        // 场景：点完菜单项随即换菜单，迟到的点击仍对应原软件和原命令（issue #020）
        let mut commands = CommandHistory::default();
        commands.replace(Commands::from([(
            MenuId::new("old"),
            ("a".into(), Command::Launch),
        )]));
        commands.replace(Commands::from([(
            MenuId::new("new"),
            ("b".into(), Command::Stop),
        )]));
        assert!(
            matches!(commands.get(&MenuId::new("old")), Some((id, Command::Launch)) if id == "a")
        );
        assert!(
            matches!(commands.get(&MenuId::new("new")), Some((id, Command::Stop)) if id == "b")
        );
        commands.replace(Commands::new());
        assert!(commands.get(&MenuId::new("old")).is_none());
    }
}
