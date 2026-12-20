//! 备份名使用 UTC 毫秒，按文件名倒序列出。
use crate::{
    activity,
    home::Home,
    manifest::ConfigFile,
    prefs,
    registry::{self, App, Result, checked_child, invalid, io_error},
    settings,
};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

#[derive(Debug, serde::Serialize)]
pub struct Backup {
    pub name: String,
}

fn directory(app: &App, c: &ConfigFile, create: bool) -> Result<PathBuf> {
    let mut dir = app.dir.clone();
    for part in ["backups", &c.id] {
        dir.push(part);
        if checked_child(&dir)?.is_none() && create {
            fs::create_dir(&dir).map_err(io_error(&dir))?;
        }
    }
    Ok(dir)
}
fn extension(c: &ConfigFile) -> &str {
    Path::new(&c.path)
        .extension()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or(&c.format)
}

fn entries(dir: &Path, c: &ConfigFile) -> Result<Vec<Backup>> {
    let mut files = Vec::new();
    if !dir.try_exists().map_err(io_error(dir))? {
        return Ok(files);
    }
    for entry in fs::read_dir(dir).map_err(io_error(dir))? {
        let path = entry.map_err(io_error(dir))?.path();
        if path.extension().and_then(|s| s.to_str()) != Some(extension(c)) {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        if stem.len() == 19
            && stem.bytes().enumerate().all(|(i, b)| {
                if i == 8 || i == 15 {
                    b == b'-'
                } else {
                    b.is_ascii_digit()
                }
            })
            && checked_child(&path)?.is_some_and(|m| m.is_file())
        {
            files.push(Backup {
                name: format!("{stem}.{}", extension(c)),
            });
        }
    }
    files.sort_by(|a, b| b.name.cmp(&a.name));
    Ok(files)
}
pub fn list(home: &Home, id: &str, config: &str) -> Result<Vec<Backup>> {
    let app = registry::info(home, id)?;
    let c = settings::config(&app, config)?;
    entries(&directory(&app, c, false)?, c)
}

fn stamp(time: Duration) -> String {
    let secs = time.as_secs();
    let mut day = secs / 86400;
    let mut year = 1970;
    let leap = |y: u64| y.is_multiple_of(4) && (!y.is_multiple_of(100) || y.is_multiple_of(400));
    loop {
        let days = if leap(year) { 366 } else { 365 };
        if day < days {
            break;
        }
        day -= days;
        year += 1;
    }
    let mut month = 1;
    for days in [
        31,
        if leap(year) { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ] {
        if day < days {
            break;
        }
        day -= days;
        month += 1;
    }
    format!(
        "{year:04}{month:02}{:02}-{:02}{:02}{:02}-{:03}",
        day + 1,
        secs / 3600 % 24,
        secs / 60 % 60,
        secs % 60,
        time.subsec_millis()
    )
}

pub(crate) fn save(home: &Home, app: &App, c: &ConfigFile, bytes: &[u8]) -> Result<Backup> {
    let keep = prefs::load(home)?.backup_keep;
    let dir = directory(app, c, true)?;
    let mut time = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_err(|e| invalid(&dir, format!("无法获取时间：{e}")))?;
    let backup = loop {
        let name = format!("{}.{}", stamp(time), extension(c));
        let path = dir.join(&name);
        match fs::File::create_new(&path) {
            Ok(mut f) => {
                if let Err(e) = f.write_all(bytes).and_then(|_| f.sync_all()) {
                    drop(f);
                    fs::remove_file(&path).map_err(io_error(&path))?;
                    return Err(io_error(&path)(e));
                }
                break Backup { name };
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                time += Duration::from_millis(1)
            }
            Err(e) => return Err(io_error(&path)(e)),
        }
    };
    for old in entries(&dir, c)?
        .into_iter()
        .filter(|b| b.name != backup.name)
        .skip(keep - 1)
    {
        // 最近一次套用的撤回副本在新方案提交前仍须可用。
        if crate::profile::pinned(app, &c.id, &old.name)? {
            continue;
        }
        let path = dir.join(old.name);
        fs::remove_file(&path).map_err(io_error(&path))?;
    }
    Ok(backup)
}
pub fn restore(home: &Home, id: &str, config: &str, name: &str) -> Result<settings::SetOutcome> {
    activity::tracked(home, id, "restore_backup", config, || {
        let app = registry::info(home, id)?;
        let c = settings::config(&app, config)?;
        let dir = directory(&app, c, false)?;
        let copy = entries(&dir, c)?
            .into_iter()
            .find(|b| b.name == name)
            .ok_or_else(|| invalid(&dir, "没有这份配置备份"))?;
        let path = dir.join(copy.name);
        let text = fs::read_to_string(&path).map_err(io_error(&path))?;
        settings::replace(home, &app, c, &text)
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{fixtures::*, prefs, settings};
    #[test]
    fn 还原到指定备份() {
        // 场景：连续改配置，指定备份还原，当前版本也留一份
        let (_tmp, h, dir) = app(RAW);
        for x in ["1", "2", "3"] {
            settings::write_raw(&h, "demo", "data", x).unwrap();
        }
        let copies = list(&h, "demo", "data").unwrap();
        restore(&h, "demo", "data", &copies[1].name).unwrap();
        assert_eq!(settings::read_raw(&h, "demo", "data").unwrap(), "1");
        let latest = &list(&h, "demo", "data").unwrap()[0];
        assert_eq!(
            fs::read_to_string(dir.join("backups/data").join(&latest.name)).unwrap(),
            "3"
        );
        assert!(restore(&h, "demo", "data", "../../aineo.toml").is_err());
    }
    #[test]
    fn 超出份数删除最旧备份() {
        // 场景：保留三份，连续改五次，留下最近三个旧版本
        let (_tmp, h, dir) = app(RAW);
        prefs::set_backup_keep(&h, 3).unwrap();
        for x in 0..=5 {
            settings::write_raw(&h, "demo", "data", &x.to_string()).unwrap();
        }
        let contents = list(&h, "demo", "data")
            .unwrap()
            .iter()
            .map(|b| fs::read_to_string(dir.join("backups/data").join(&b.name)).unwrap())
            .collect::<Vec<_>>();
        assert_eq!(contents, ["4", "3", "2"]);
    }
}
