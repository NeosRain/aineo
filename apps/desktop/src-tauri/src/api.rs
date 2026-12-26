//! 桌面端与核心库之间的视图和操作，独立于窗口状态。
use aineo_core::{
    action, activity, backup,
    home::Home,
    hotkeys, install, launch,
    manifest::{Manifest, Source},
    prefs,
    registry::{self, ScanError},
    settings, toggle,
};
use serde::Serialize;
use std::path::PathBuf;

#[derive(Serialize)]
pub struct ListView {
    pub apps: Vec<AppView>,
    pub errors: Vec<ScanError>,
}

#[derive(Serialize)]
pub struct AppView {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub category: Option<String>,
    pub ui: bool,
    pub homepage: Option<String>,
    pub tags: Vec<String>,
    pub source: &'static str,
    pub running: bool,
    pub external: bool,
}

fn summary(home: &Home, manifest: Manifest) -> Result<AppView, registry::Error> {
    let state = launch::try_status(home, &manifest.id)?;
    Ok(AppView {
        id: manifest.id,
        name: manifest.name,
        version: manifest.version,
        description: manifest.description,
        category: manifest.category,
        ui: manifest.ui.is_some(),
        homepage: manifest.homepage,
        tags: manifest.tags,
        source: manifest.source.kind(),
        running: state.is_running(),
        external: state.is_external(),
    })
}

pub fn open_ui(home: &Home, id: &str) -> Result<(), String> {
    aineo_core::ui::open(home, id, |url| {
        tauri_plugin_opener::open_url(url, None::<&str>).map_err(|e| e.to_string())
    })
    .map_err(|e| e.to_string())
}

pub fn list(home: &Home) -> ListView {
    let registry::Scan { apps, mut errors } = registry::scan(home);
    let mut views = Vec::new();
    for app in apps {
        let folder = app.manifest.id.clone();
        match summary(home, app.manifest) {
            Ok(view) => views.push(view),
            Err(error) => errors.push(ScanError {
                folder,
                reason: error.to_string(),
            }),
        }
    }
    ListView {
        apps: views,
        errors,
    }
}

#[derive(Serialize)]
pub struct AppDetail {
    pub tray: bool,
    #[serde(flatten)]
    pub app: AppView,
    pub dir: PathBuf,
    pub program: String,
    pub args: Vec<String>,
    pub cwd: PathBuf,
    pub source_location: SourceLocation,
    pub logs: Vec<String>,
}

#[derive(Debug, PartialEq, Serialize)]
pub enum SourceLocation {
    Url(String),
    Folder(PathBuf),
}

pub fn source_location(dir: &std::path::Path, source: &Source) -> SourceLocation {
    match source {
        Source::Local { path } => SourceLocation::Folder(path.clone()),
        Source::Copy => SourceLocation::Folder(dir.join("app")),
        Source::GithubRelease { repo, .. } => {
            SourceLocation::Url(format!("https://github.com/{repo}"))
        }
        Source::Git { url, .. } => {
            SourceLocation::Url(url.strip_suffix(".git").unwrap_or(url).to_owned())
        }
    }
}

pub fn detail(home: &Home, id: &str) -> Result<AppDetail, String> {
    let registry::App { dir, manifest } = registry::info(home, id).map_err(|e| e.to_string())?;
    let source_location = source_location(&dir, &manifest.source);
    let logs = aineo_core::logs::tail(home, id, 200).map_err(|e| e.to_string())?;
    Ok(AppDetail {
        tray: manifest.tray,
        dir,
        program: manifest.run.program.clone(),
        args: manifest.run.args.clone(),
        cwd: manifest.run.cwd.clone(),
        app: summary(home, manifest).map_err(|e| e.to_string())?,
        source_location,
        logs,
    })
}

pub fn launch(home: &Home, id: &str) -> Result<(), String> {
    activity::record_result(
        home,
        id,
        "launch",
        launch::launch(home, id, launch::Mode::Detached),
    )
    .map(|_| ())
    .map_err(|e| e.to_string())
}

pub fn stop(home: &Home, id: &str) -> Result<(), String> {
    activity::record_result(home, id, "stop", launch::stop(home, id)).map_err(|e| e.to_string())
}

pub fn register(
    home: &Home,
    path: &std::path::Path,
    options: registry::RegisterOptions,
) -> Result<(), String> {
    activity::record_app(
        home,
        options.id.clone(),
        "register",
        registry::register(home, path, options),
    )
    .map(|_| ())
    .map_err(|e| e.to_string())
}

pub fn install(home: &Home, repo: &str, options: install::InstallOptions) -> Result<(), String> {
    activity::record_app(
        home,
        options.id.clone(),
        "install",
        install::install(home, repo, options),
    )
    .map(|_| ())
    .map_err(|e| format!("安装「{repo}」失败：{e}"))
}

/// 返回是否实际更新，以便界面区分“已是最新版本”。
pub fn update(home: &Home, id: &str) -> Result<bool, String> {
    activity::record_result(home, id, "update", install::update(home, id))
        .map(|outcome| matches!(outcome, install::UpdateOutcome::Updated { .. }))
        .map_err(|e| e.to_string())
}

pub fn uninstall(home: &Home, id: &str, purge: bool) -> Result<(), String> {
    activity::record_result(home, id, "uninstall", registry::uninstall(home, id, purge))
        .map_err(|e| e.to_string())
}

#[derive(Serialize)]
pub struct BackupView {
    pub name: String,
    pub size: u64,
    pub modified_ms: u128,
}

pub fn app_settings(home: &Home, id: &str) -> Result<settings::AppSettings, String> {
    settings::describe(home, id).map_err(|e| format!("软件「{id}」：{e}"))
}

pub fn set_setting(
    home: &Home,
    id: &str,
    key: &str,
    value: serde_json::Value,
) -> Result<settings::SetOutcome, String> {
    settings::set(home, id, key, value).map_err(|e| format!("软件「{id}」：{e}"))
}

pub fn read_config(home: &Home, id: &str, key: &str) -> Result<String, String> {
    settings::read_raw(home, id, key).map_err(|e| format!("软件「{id}」：{e}"))
}

pub fn write_config(
    home: &Home,
    id: &str,
    key: &str,
    text: &str,
) -> Result<settings::SetOutcome, String> {
    settings::write_raw(home, id, key, text).map_err(|e| format!("软件「{id}」：{e}"))
}

pub fn list_backups(home: &Home, id: &str, key: &str) -> Result<Vec<BackupView>, String> {
    let copies = backup::list(home, id, key).map_err(|e| format!("软件「{id}」：{e}"))?;
    let dir = registry::info(home, id).map_err(|e| e.to_string())?.dir;
    copies
        .into_iter()
        .map(|copy| {
            // 只补充核心库已校验并列出的文件信息，前端不能指定路径。
            let path = dir.join("backups").join(key).join(&copy.name);
            let failure = |e| format!("无法读取软件「{id}」的备份「{}」：{e}", path.display());
            if registry::canonicalize(&path).map_err(failure)? != path || !path.starts_with(&dir) {
                return Err(format!(
                    "软件「{id}」的备份路径越界：「{}」",
                    path.display()
                ));
            }
            let meta = path.metadata().map_err(failure)?;
            let modified = meta.modified().map_err(failure)?;
            let modified_ms = modified
                .duration_since(std::time::UNIX_EPOCH)
                .map_err(|e| format!("软件「{id}」的备份时间无效「{}」：{e}", path.display()))?
                .as_millis();
            Ok(BackupView {
                name: copy.name,
                size: meta.len(),
                modified_ms,
            })
        })
        .collect()
}

pub fn restore_backup(
    home: &Home,
    id: &str,
    key: &str,
    name: &str,
) -> Result<settings::SetOutcome, String> {
    backup::restore(home, id, key, name).map_err(|e| format!("软件「{id}」：{e}"))
}

pub fn set_toggle(
    home: &Home,
    id: &str,
    key: &str,
    on: bool,
) -> Result<toggle::ToggleView, registry::Error> {
    toggle::set(home, &toggle::SystemHost, id, key, on)
}

pub fn run_action(home: &Home, id: &str, key: &str) -> Result<action::ActionOutcome, String> {
    action::run(home, id, key).map_err(|e| format!("软件「{id}」：{e}"))
}

pub fn hotkeys_overview(home: &Home) -> hotkeys::Overview {
    hotkeys::overview(home, &toggle::SystemHost)
}

pub fn hotkeys_check(
    home: &Home,
    id: &str,
    key: &str,
    combos: &[hotkeys::Combo],
) -> Result<Vec<hotkeys::Row>, String> {
    hotkeys::check(home, &toggle::SystemHost, id, key, combos).map_err(|e| e.to_string())
}

pub fn hotkeys_assign(
    home: &Home,
    id: &str,
    key: &str,
    combos: &[hotkeys::Combo],
    clear: &[hotkeys::Combo],
) -> Result<Vec<String>, String> {
    hotkeys::assign(home, &toggle::SystemHost, id, key, combos, clear).map_err(|e| e.to_string())
}

pub fn get_prefs(home: &Home) -> Result<prefs::Prefs, String> {
    prefs::load(home).map_err(|e| e.to_string())
}

pub fn set_prefs(home: &Home, backup_keep: usize) -> Result<prefs::Prefs, String> {
    if !(1..=100).contains(&backup_keep) {
        return Err("配置备份份数必须为 1 到 100 的整数".into());
    }
    prefs::set_backup_keep(home, backup_keep).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use aineo_core::home::Home;
    use std::fs;

    fn fixture(source: &str) -> (tempfile::TempDir, Home) {
        let tmp = tempfile::tempdir().unwrap();
        let home = Home::new(tmp.path());
        let dir = home.apps_dir().join("demo");
        fs::create_dir_all(dir.join("logs")).unwrap();
        fs::write(
            dir.join("aineo.toml"),
            format!(
                r#"
id = "demo"
name = "演示"
version = "v1"
description = "语音合成"
tags = ["语音", "效率"]
[run]
program = "python"
args = ["app.py"]
cwd = "app"
[source]
{source}
"#
            ),
        )
        .unwrap();
        (tmp, home)
    }

    #[test]
    fn 设置命令返回core结构() {
        // 场景：在临时根目录修改偏好和软件配置，开关、备份、还原与操作错误沿用核心库结果
        let (_tmp, home) = fixture(
            r#"kind = "copy"
[[config]]
id = "data"
path = "config/data.json"
[[setting]]
id = "visible"
config = "data"
label = "显示"
type = "bool"
key = "visible"
[[toggle]]
id = "show"
label = "显示"
controls = ["setting"]
setting = "visible""#,
        );
        assert_eq!(get_prefs(&home).unwrap().backup_keep, 10);
        assert_eq!(set_prefs(&home, 2).unwrap().backup_keep, 2);
        assert!(set_prefs(&home, 101).is_err());
        assert_eq!(get_prefs(&home).unwrap().backup_keep, 2);
        assert!(!app_settings(&home, "demo").unwrap().configs[0].exists);
        let raw = r#"{"visible":false}"#;
        assert!(
            write_config(&home, "demo", "data", raw)
                .unwrap()
                .backup
                .is_none()
        );
        assert!(write_config(&home, "demo", "data", "{").is_err());
        assert_eq!(read_config(&home, "demo", "data").unwrap(), raw);
        let outcome = set_setting(&home, "demo", "visible", true.into()).unwrap();
        assert!(!outcome.needs_restart);
        let view = app_settings(&home, "demo").unwrap();
        assert_eq!(view.configs[0].settings[0].value, true);
        assert_eq!(view.toggles[0].state, "on");
        let copies = list_backups(&home, "demo", "data").unwrap();
        assert_eq!(copies.len(), 1);
        assert_eq!(copies[0].name, outcome.backup.unwrap().name);
        assert_eq!(copies[0].size, 17);
        restore_backup(&home, "demo", "data", &copies[0].name).unwrap();
        assert_eq!(read_config(&home, "demo", "data").unwrap(), raw);
        assert_eq!(set_toggle(&home, "demo", "show", true).unwrap().state, "on");
        assert!(
            run_action(&home, "demo", "missing")
                .unwrap_err()
                .contains("没有操作")
        );
    }

    #[test]
    fn 列出软件含标签和运行状态() {
        // 场景：有效软件与坏清单共存，列表保留标签和运行状态并逐项报告错误
        let (_tmp, home) = fixture("kind = 'copy'");
        let bad = home.apps_dir().join("bad");
        fs::create_dir(&bad).unwrap();
        fs::write(bad.join("aineo.toml"), "???").unwrap();
        let view = list(&home);
        assert_eq!(view.apps.len(), 1);
        assert_eq!(view.errors.len(), 1);
        assert_eq!(view.errors[0].folder, "bad");
        let app = &view.apps[0];
        assert_eq!(app.id, "demo");
        assert_eq!(app.name, "演示");
        assert_eq!(app.version, "v1");
        assert_eq!(app.description, "语音合成");
        assert_eq!(app.tags, ["语音", "效率"]);
        assert_eq!(app.source, "copy");
        assert!(!app.running);
        assert!(!app.external);
    }

    #[test]
    fn 详情含入口位置和日志() {
        // 场景：日志超过 200 行，详情只含末尾 200 行和完整入口、软件位置
        let (_tmp, home) = fixture("kind = 'copy'");
        let dir = registry::canonicalize(home.apps_dir().join("demo")).unwrap();
        fs::write(
            dir.join("logs/latest.log"),
            format!("旧\n{}末行\n", "新\n".repeat(199)),
        )
        .unwrap();
        let view = detail(&home, "demo").unwrap();
        assert_eq!(view.dir, dir);
        assert_eq!(view.program, "python");
        assert!(!view.app.external);
        assert_eq!(view.args, ["app.py"]);
        assert_eq!(view.cwd.to_str(), Some("app"));
        assert_eq!(view.logs.len(), 200);
        assert_eq!(view.logs[0], "新");
        assert_eq!(view.logs[199], "末行");
        assert_eq!(
            view.source_location,
            SourceLocation::Folder(dir.join("app"))
        );
        assert_eq!(serde_json::to_value(view).unwrap()["id"], "demo");
    }

    #[test]
    fn 源码位置按来源区分() {
        // 场景：GitHub Release 和 Git 指向仓库网页，原地登记指向原文件夹
        for source in [
            "kind = 'github-release'\nrepo = 'org/demo'\ntag = 'v1'\nasset = 'a.zip'\nsha256 = ''\nverified = false",
            "kind = 'git'\nurl = 'https://github.com/org/demo.git'\nrev = 'abc'",
        ] {
            let (_tmp, home) = fixture(source);
            assert_eq!(
                detail(&home, "demo").unwrap().source_location,
                SourceLocation::Url("https://github.com/org/demo".into())
            );
        }
        let (_tmp, home) = fixture("kind = 'local'\npath = 'original'");
        assert_eq!(
            detail(&home, "demo").unwrap().source_location,
            SourceLocation::Folder("original".into())
        );
    }

    #[test]
    fn 操作失败返回中文错误() {
        // 场景：启动不存在的软件，提示中文原因及对应 ID
        let tmp = tempfile::tempdir().unwrap();
        assert_eq!(
            launch(&Home::new(tmp.path()), "missing").unwrap_err(),
            "没有这个软件：missing"
        );
    }
}
