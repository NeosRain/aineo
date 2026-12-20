//! GitHub Release 更新检查。只记录可更新项，不下载本体。
#[cfg(test)]
mod tests;

use crate::{
    home::Home,
    install,
    manifest::Source,
    prefs,
    registry::{self, Result, checked_child, invalid, io_error},
};
use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
};

#[derive(Debug, Serialize, Deserialize, Default)]
pub struct Report {
    pub checked_at: String,
    pub apps: Vec<AppUpdate>,
    pub aineo: Option<AineoUpdate>,
    pub error: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct AppUpdate {
    pub id: String,
    pub from: String,
    pub to: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct AineoUpdate {
    pub current: String,
    pub latest: String,
}

fn newer(current: &str, latest: &str) -> std::result::Result<bool, std::num::ParseIntError> {
    let parts = |s: &str| {
        s.strip_prefix('v')
            .unwrap_or(s)
            .split('.')
            .map(str::parse::<u64>)
            .collect::<std::result::Result<Vec<_>, _>>()
    };
    Ok(parts(current)? < parts(latest)?)
}

fn aineo(home: &Home) -> Result<Option<AineoUpdate>> {
    let tag = install::latest_tag("NeosRain/aineo", &home.root)?;
    let latest = tag.strip_prefix('v').unwrap_or(&tag);
    let current = crate::version();
    let available = newer(current, &tag)
        .map_err(|_| invalid(&home.root, format!("aineo 版本号无效：{tag}")))?;
    Ok(available.then(|| AineoUpdate {
        current: current.into(),
        latest: latest.into(),
    }))
}

pub(crate) fn cache_dir(home: &Home) -> Result<PathBuf> {
    fs::create_dir_all(&home.root).map_err(io_error(&home.root))?;
    let dir = dunce::canonicalize(&home.root)
        .map_err(io_error(&home.root))?
        .join("cache");
    if checked_child(&dir)?.is_none() {
        fs::create_dir_all(&dir).map_err(io_error(&dir))?;
        checked_child(&dir)?;
    }
    Ok(dir)
}

fn read(path: &Path) -> Result<Report> {
    if checked_child(path)?.is_none() {
        return Ok(Report::default());
    }
    let bytes = fs::read(path).map_err(io_error(path))?;
    serde_json::from_slice(&bytes).map_err(|e| invalid(path, format!("更新检查缓存损坏：{e}")))
}

// 别的入口也可能已更新或卸载软件，缓存不应继续标记这些项。
pub fn cached(home: &Home) -> Result<Report> {
    let path = cache_dir(home)?.join("updates.json");
    let mut report = read(&path)?;
    report
        .apps
        .retain(|item| match registry::info(home, &item.id) {
            Ok(app) => {
                matches!(app.manifest.source, Source::GithubRelease { .. })
                    && app.manifest.version == item.from
            }
            Err(registry::Error::Missing(_)) => false,
            Err(e) => {
                eprintln!("无法核对软件「{}」的缓存版本：{e}", item.id);
                false
            }
        });
    if report
        .aineo
        .as_ref()
        .is_some_and(|item| item.current != crate::version())
    {
        report.aineo = None;
    }
    Ok(report)
}

pub fn check(home: &Home, force: bool) -> Result<Report> {
    let now = Local::now();
    let mut previous = cached(home)?;
    if !force
        && DateTime::parse_from_rfc3339(&previous.checked_at)
            .is_ok_and(|date| date.with_timezone(&Local).date_naive() == now.date_naive())
    {
        return Ok(previous);
    }
    let mut report = Report {
        checked_at: now.to_rfc3339(),
        ..Default::default()
    };
    let scan = registry::scan(home);
    let mut errors: Vec<_> = scan
        .errors
        .into_iter()
        .map(|e| format!("{}：{}", e.folder, e.reason))
        .collect();
    for app in scan.apps {
        let id = &app.manifest.id;
        match install::update_tag(&app) {
            Ok(Some(to)) => report.apps.push(AppUpdate {
                id: id.clone(),
                from: app.manifest.version,
                to,
            }),
            Ok(None) => {}
            Err(e) => {
                errors.push(format!("{id}：{e}"));
                if let Some(index) = previous.apps.iter().position(|p| p.id == *id) {
                    report.apps.push(previous.apps.swap_remove(index));
                }
            }
        }
    }
    report.aineo = match aineo(home) {
        Ok(item) => item,
        Err(e) => {
            errors.push(format!("aineo：{e}"));
            previous.aineo
        }
    };
    if !errors.is_empty() {
        report.error = Some(errors.join("；"));
    }
    let path = cache_dir(home)?.join("updates.json");
    let bytes = serde_json::to_vec(&report)
        .map_err(|e| invalid(&path, format!("生成更新检查缓存失败：{e}")))?;
    prefs::atomic_write_bytes(&path, &bytes)?;
    Ok(report)
}
