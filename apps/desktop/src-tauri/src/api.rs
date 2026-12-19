//! 桌面端与核心库之间的视图和操作，独立于窗口状态。
use aineo_core::{
    home::Home,
    install,
    launch::{self, RunState},
    manifest::{Manifest, Source},
    registry::{self, ScanError},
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
    pub tags: Vec<String>,
    pub source: &'static str,
    pub running: bool,
}

fn summary(home: &Home, manifest: Manifest) -> Result<AppView, registry::Error> {
    let state = launch::try_status(home, &manifest.id)?;
    Ok(AppView {
        id: manifest.id,
        name: manifest.name,
        version: manifest.version,
        description: manifest.description,
        tags: manifest.tags,
        source: manifest.source.kind(),
        running: matches!(state, RunState::Running { .. }),
    })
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
    launch::launch(home, id, launch::Mode::Detached)
        .map(|_| ())
        .map_err(|e| e.to_string())
}

pub fn stop(home: &Home, id: &str) -> Result<(), String> {
    launch::stop(home, id).map_err(|e| e.to_string())
}

pub fn register(
    home: &Home,
    path: &std::path::Path,
    options: registry::RegisterOptions,
) -> Result<(), String> {
    registry::register(home, path, options)
        .map(|_| ())
        .map_err(|e| e.to_string())
}

pub fn install(home: &Home, repo: &str, options: install::InstallOptions) -> Result<(), String> {
    install::install(home, repo, options)
        .map(|_| ())
        .map_err(|e| format!("安装「{repo}」失败：{e}"))
}

/// 返回是否实际更新，以便界面区分“已是最新版本”。
pub fn update(home: &Home, id: &str) -> Result<bool, String> {
    install::update(home, id)
        .map(|outcome| matches!(outcome, install::UpdateOutcome::Updated { .. }))
        .map_err(|e| e.to_string())
}

pub fn uninstall(home: &Home, id: &str, purge: bool) -> Result<(), String> {
    registry::uninstall(home, id, purge).map_err(|e| e.to_string())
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
