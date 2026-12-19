//! aineo 自己的偏好。修改一项时保留未知字段与注释。
use crate::{
    home::Home,
    registry::{Result, checked_child, invalid, io_error},
};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};
use toml_edit::DocumentMut;

#[derive(Debug, serde::Serialize)]
pub struct Prefs {
    pub backup_keep: usize,
}

fn document(home: &Home) -> Result<(PathBuf, DocumentMut)> {
    let path = dunce::canonicalize(&home.root)
        .map_err(io_error(&home.root))?
        .join("settings.toml");
    let doc = if checked_child(&path)?.is_some() {
        fs::read_to_string(&path)
            .map_err(io_error(&path))?
            .parse()
            .map_err(|e: toml_edit::TomlError| {
                invalid(&path, format!("偏好文件格式错误：{}", e.message()))
            })?
    } else {
        DocumentMut::new()
    };
    Ok((path, doc))
}
pub fn load(home: &Home) -> Result<Prefs> {
    if !home.root.try_exists().map_err(io_error(&home.root))? {
        return Ok(Prefs { backup_keep: 10 });
    }
    let (path, doc) = document(home)?;
    let backup_keep = match doc.get("backup_keep") {
        None => 10,
        Some(v) => v
            .as_integer()
            .and_then(|n| usize::try_from(n).ok())
            .filter(|n| *n > 0)
            .ok_or_else(|| invalid(&path, "备份份数必须为正整数"))?,
    };
    Ok(Prefs { backup_keep })
}
pub fn set_backup_keep(home: &Home, backup_keep: usize) -> Result<Prefs> {
    fs::create_dir_all(&home.root).map_err(io_error(&home.root))?;
    let (path, mut doc) = document(home)?;
    let n = i64::try_from(backup_keep)
        .ok()
        .filter(|n| *n > 0)
        .ok_or_else(|| invalid(&path, "备份份数必须为正整数"))?;
    doc["backup_keep"] = toml_edit::value(n);
    atomic_write(&path, &doc.to_string())?;
    Ok(Prefs { backup_keep })
}

pub(crate) fn atomic_write(path: &Path, text: &str) -> Result<()> {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let temp = path.with_file_name(format!(
        ".aineo-{}-{}.tmp",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let mut f = fs::File::create_new(&temp).map_err(io_error(&temp))?;
    let result = f.write_all(text.as_bytes()).and_then(|_| f.sync_all());
    drop(f);
    if let Err(e) = result.and_then(|_| fs::rename(&temp, path)) {
        fs::remove_file(&temp).map_err(|cleanup| {
            invalid(path, format!("写入失败：{e}；临时文件清理失败：{cleanup}"))
        })?;
        return Err(io_error(path)(e));
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn 没有偏好文件时默认保留10份() {
        // 场景：新根目录没有偏好文件，默认保留十份
        let tmp = tempfile::tempdir().unwrap();
        assert_eq!(load(&Home::new(tmp.path())).unwrap().backup_keep, 10);
    }
}
