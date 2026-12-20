use super::*;
use crate::{
    prefs,
    registry::{App, checked_child, invalid, io_error},
    toggle::system::{execute, utility},
};
use std::{fs, path::Path};

const ROOT: &str = r"HKCU\Control Panel\NotifyIconSettings";
const UNSUPPORTED: &str = "不支持收进溢出区，需要可读取的 Windows 11 NotifyIconSettings";

#[derive(Clone, Serialize, serde::Deserialize)]
pub struct Icon {
    pub key: String,
    pub exe: String,
    pub promoted: Option<u32>,
}

pub trait Host {
    fn icons(&self) -> Result<Option<Vec<Icon>>>;
    fn promote(&self, key: &str, value: Option<u32>) -> Result<()>;
}

impl Host for toggle::SystemHost {
    fn icons(&self) -> Result<Option<Vec<Icon>>> {
        // 类型化枚举避免解析本地化的 reg query 输出和损坏非 ASCII 路径。
        let json = execute(utility("WindowsPowerShell/v1.0/powershell.exe")?.args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            include_str!("icons.ps1"),
        ]))?;
        serde_json::from_str(&json)
            .map_err(|e| invalid(Path::new(ROOT), format!("托盘偏好格式错误：{e}")))
    }
    fn promote(&self, key: &str, value: Option<u32>) -> Result<()> {
        if key.is_empty() || !key.bytes().all(|b| b.is_ascii_digit()) {
            return Err(invalid(Path::new(ROOT), "托盘子键必须为数字"));
        }
        let path = format!(r"{ROOT}\{key}");
        let mut cmd = utility("reg.exe")?;
        cmd.args([
            if value.is_some() { "add" } else { "delete" },
            &path,
            "/v",
            "IsPromoted",
            "/f",
        ]);
        if let Some(n) = value {
            cmd.args(["/t", "REG_DWORD", "/d", &n.to_string()]);
        }
        execute(&mut cmd)
            .map_err(|e| invalid(Path::new(&path), format!("写入托盘偏好失败：{e}")))?;
        Ok(())
    }
}

fn normalize(raw: &str) -> String {
    let raw = raw.replace('\\', "/");
    let (prefix, tail) = raw.split_once('/').unwrap_or((&raw, ""));
    for (guid, var, fallback, suffix) in [
        (
            "{6D809377-6AF0-444B-8957-A3773F02200E}",
            "ProgramFiles",
            "C:/Program Files",
            "",
        ),
        (
            "{7C5A40EF-A0FB-4BFC-874A-C0F2E0B9FA8E}",
            "ProgramFiles(x86)",
            "C:/Program Files (x86)",
            "",
        ),
        (
            "{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}",
            "SystemRoot",
            "C:/Windows",
            "/System32",
        ),
    ] {
        if prefix.eq_ignore_ascii_case(guid) {
            let base = std::env::var(var).unwrap_or_else(|_| fallback.into());
            return format!("{base}{suffix}/{tail}")
                .replace('\\', "/")
                .to_lowercase();
        }
    }
    raw.to_lowercase()
}

fn target(app: &App) -> Result<String> {
    let m = &app.manifest;
    let cwd = app.dir.join(&m.run.cwd);
    let exe = match launch::find_program(&m.id, &cwd, &m.run)? {
        Some(p) => registry::canonicalize(&p).map_err(io_error(&p))?,
        None => cwd.join(&m.run.program),
    };
    Ok(normalize(&exe.to_string_lossy()))
}

#[derive(Serialize)]
pub struct FoldStatus {
    pub folded: bool,
    pub reason: Option<String>,
}

pub fn fold_status(home: &Home, host: &dyn Host, id: &str) -> Result<FoldStatus> {
    let app = registry::info(home, id)?;
    let folded = checked_child(&app.dir.join("tray.json"))?.is_some();
    let reason = if app.manifest.tray {
        Some("软件已适配托盘托管".into())
    } else {
        let exe = target(&app)?;
        match host.icons() {
            Ok(None) => Some(UNSUPPORTED.into()),
            Err(e) => Some(format!("{UNSUPPORTED}：{e}")),
            Ok(Some(icons)) if !folded && !icons.iter().any(|i| normalize(&i.exe) == exe) => Some(
                format!("软件「{id}」尚无匹配的托盘图标「{exe}」，请先启动软件"),
            ),
            _ => None,
        }
    };
    Ok(FoldStatus { folded, reason })
}

fn records(path: &Path) -> Result<Vec<Icon>> {
    if checked_child(path)?.is_none() {
        return Ok(vec![]);
    }
    let bytes = fs::read(path).map_err(io_error(path))?;
    serde_json::from_slice(&bytes).map_err(|e| invalid(path, format!("托盘记录格式错误：{e}")))
}

pub fn fold(home: &Home, host: &dyn Host, id: &str, on: bool) -> Result<()> {
    let app = registry::info(home, id)?;
    if !on {
        return restore(&app.dir, host);
    }
    if app.manifest.tray {
        return Err(invalid(&app.dir, "已适配软件不能收进溢出区"));
    }
    let _lock = crate::migrate::lock(&app.dir)?;
    let path = app.dir.join("tray.json");
    let exe = target(&app)?;
    let mut saved = records(&path)?;
    let icons = host
        .icons()
        .map_err(|e| invalid(&path, format!("读取托盘偏好失败：{e}")))?
        .ok_or_else(|| invalid(&path, UNSUPPORTED))?;
    let matching: Vec<_> = icons
        .into_iter()
        .filter(|i| normalize(&i.exe) == exe)
        .collect();
    if matching.is_empty() {
        return Err(invalid(&path, format!("没有匹配的托盘图标「{exe}」")));
    }
    for icon in &matching {
        if !saved
            .iter()
            .any(|s| s.key == icon.key && normalize(&s.exe) == exe)
        {
            saved.push(icon.clone());
        }
    }
    // 先落盘，部分写入失败后仍能恢复。重复开启保留第一次的原值。
    prefs::atomic_write(
        &path,
        &serde_json::to_string_pretty(&saved)
            .map_err(|e| invalid(&path, format!("生成托盘记录失败：{e}")))?,
    )?;
    for icon in matching {
        if icon.promoted != Some(0) {
            host.promote(&icon.key, Some(0))
                .map_err(|e| invalid(&path, format!("收进溢出区失败：{e}")))?;
        }
    }
    Ok(())
}

pub(crate) fn restore(dir: &Path, host: &dyn Host) -> Result<()> {
    let path = dir.join("tray.json");
    if checked_child(&path)?.is_none() {
        return Ok(());
    }
    let _lock = crate::migrate::lock(dir)?;
    let saved = records(&path)?;
    let icons = host
        .icons()
        .map_err(|e| invalid(&path, format!("读取托盘偏好失败：{e}")))?
        .ok_or_else(|| invalid(&path, UNSUPPORTED))?;
    for old in saved {
        // 子键可能已消失或分配给别的软件，不能直接按记录写注册表。
        if let Some(now) = icons
            .iter()
            .find(|i| i.key == old.key && normalize(&i.exe) == normalize(&old.exe))
            && now.promoted != old.promoted
        {
            host.promote(&now.key, old.promoted)
                .map_err(|e| invalid(&path, format!("恢复托盘偏好失败：{e}")))?;
        }
    }
    fs::remove_file(&path).map_err(io_error(&path))
}

pub(crate) fn restore_all(home: &Home, host: &dyn Host) -> Result<()> {
    // 清单损坏或已删除时也要能找回记录。
    let Some(apps) = registry::apps_dir(home)? else {
        return Ok(());
    };
    let mut errors = vec![];
    for entry in fs::read_dir(&apps).map_err(io_error(&apps))? {
        let result = (|| {
            let dir = entry.map_err(io_error(&apps))?.path();
            if dir
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(crate::id::is_valid_id)
                && checked_child(&dir)?.is_some_and(|m| m.is_dir())
            {
                restore(&dir, host)?;
            }
            Ok::<_, registry::Error>(())
        })();
        if let Err(e) = result {
            errors.push(e.to_string())
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(invalid(&apps, errors.join("；")))
    }
}
