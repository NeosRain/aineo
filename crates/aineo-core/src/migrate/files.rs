use super::*;
use sha2::{Digest, Sha256};
use std::io::Read;

pub(super) fn read(path: &Path) -> Result<String> {
    checked_child(path)?;
    fs::read_to_string(path).map_err(io_error(path))
}
pub(super) fn rollback(path: &Path, error: registry::Error, undo: Result<()>) -> registry::Error {
    match undo {
        Ok(()) => error,
        Err(e) => invalid(path, format!("{error}；回滚失败：{e}")),
    }
}
pub(super) fn write_new(path: &Path, data: &[u8]) -> Result<()> {
    let mut file = fs::File::create_new(path).map_err(io_error(path))?;
    if let Err(e) = file.write_all(data).and_then(|_| file.sync_all()) {
        drop(file);
        return Err(rollback(path, io_error(path)(e), unlink(path)));
    }
    Ok(())
}
pub(super) fn unlink(path: &Path) -> Result<()> {
    fs::remove_file(path).map_err(io_error(path))
}
pub(super) fn replace(path: &Path, data: &[u8]) -> Result<()> {
    checked_child(path)?;
    let tmp = path.with_extension("migration.tmp");
    write_new(&tmp, data)?;
    if let Err(e) = fs::rename(&tmp, path) {
        return Err(rollback(path, io_error(path)(e), unlink(&tmp)));
    }
    Ok(())
}
pub(super) fn encode<T: Serialize>(path: &Path, value: &T) -> Result<Vec<u8>> {
    serde_json::to_vec_pretty(value).map_err(|e| invalid(path, format!("迁移数据编码失败：{e}")))
}
pub(super) fn protected(path: &Path) -> bool {
    ["ProgramFiles", "ProgramFiles(x86)", "ProgramW6432"]
        .into_iter()
        .filter_map(std::env::var_os)
        .any(|root| {
            path.ancestors()
                .any(|p| p.as_os_str().eq_ignore_ascii_case(&root))
        })
}
pub(super) fn check_roots(from: &Path, dir: &Path) -> Result<()> {
    let root = dir
        .parent()
        .and_then(Path::parent)
        .ok_or_else(|| invalid(dir, "找不到根目录"))?;
    let parent = from
        .parent()
        .ok_or_else(|| invalid(from, "不能迁移磁盘根目录"))?;
    if !from.is_absolute()
        || from.starts_with(root)
        || root.starts_with(from)
        || from
            .components()
            .any(|c| c == std::path::Component::ParentDir)
        || registry::canonicalize(parent).map_err(io_error(parent))? != parent
        || [
            "SystemRoot",
            "USERPROFILE",
            "ProgramFiles",
            "ProgramW6432",
            "ProgramFiles(x86)",
            "ProgramData",
        ]
        .into_iter()
        .filter_map(std::env::var_os)
        .any(|p| Path::new(&p).starts_with(from))
        || std::env::var_os("SystemRoot").is_some_and(|p| from.starts_with(p))
    {
        return Err(invalid(from, "原文件夹与根目录重叠或路径不安全"));
    }
    checked_child(from)?;
    Ok(())
}
pub(super) fn check_dlls(root: &Path, com: &[Component]) -> Result<()> {
    for c in com {
        let path = root.join(&c.dll);
        if !path.starts_with(root) || !checked_child(&path)?.is_some_and(|m| m.is_file()) {
            return Err(invalid(&path, "系统登记 DLL 不存在或越界"));
        }
    }
    Ok(())
}

// 在删除原件前还能发现同大小的配置修改。文件名、内容和空目录都参与校验。
#[derive(Default)]
struct Snapshot {
    files: u64,
    bytes: u64,
    hash: Sha256,
}
impl Snapshot {
    fn visit(&mut self, dir: &Path) -> Result<()> {
        let mut entries = fs::read_dir(dir)
            .map_err(io_error(dir))?
            .collect::<std::io::Result<Vec<_>>>()
            .map_err(io_error(dir))?;
        entries.sort_by_key(|e| e.file_name());
        for entry in entries {
            let path = entry.path();
            let meta = checked_child(&path)?.ok_or_else(|| invalid(&path, "校验时文件消失"))?;
            self.hash.update(entry.file_name().as_encoded_bytes());
            self.hash.update([0]);
            if meta.is_dir() {
                self.hash.update(b"d");
                self.visit(&path)?;
                self.hash.update(b"/");
            } else if meta.is_file() {
                self.files += 1;
                self.bytes += meta.len();
                self.hash.update(b"f");
                self.hash.update(meta.len().to_le_bytes());
                let mut file = fs::File::open(&path).map_err(io_error(&path))?;
                let mut buffer = vec![0; 65536];
                loop {
                    let n = file.read(&mut buffer).map_err(io_error(&path))?;
                    if n == 0 {
                        break;
                    }
                    self.hash.update(&buffer[..n]);
                }
            } else {
                return Err(invalid(&path, "不能迁移特殊文件"));
            }
        }
        Ok(())
    }
}
pub(super) fn fingerprint(dir: &Path) -> Result<String> {
    if !checked_child(dir)?.is_some_and(|m| m.is_dir()) {
        return Err(invalid(dir, "无法校验软件文件夹"));
    }
    let mut s = Snapshot::default();
    s.visit(dir)?;
    Ok(format!(
        "{}:{}:{}",
        s.files,
        s.bytes,
        hex::encode(s.hash.finalize())
    ))
}
pub(super) fn copy_verified(from: &Path, to: &Path) -> Result<String> {
    let expected = fingerprint(from)?;
    fs::create_dir(to).map_err(io_error(to))?;
    let result = registry::copy_contents(from, to)
        .and_then(|_| fingerprint(to))
        .and_then(|got| {
            if got == expected {
                Ok(got)
            } else {
                Err(invalid(to, "复制后文件数、总大小或内容不一致"))
            }
        });
    result.map_err(|e| rollback(to, e, registry::remove_tree(to)))
}

pub(super) fn remap(value: &Path, from: &Path, to: &Path) -> PathBuf {
    value.strip_prefix(from).map_or_else(
        |_| value.to_owned(),
        |tail| {
            if tail.as_os_str().is_empty() {
                to.to_owned()
            } else {
                to.join(tail)
            }
        },
    )
}
fn move_value(v: &mut toml::Value, r: &Record) {
    if let Some(path) = v.as_str() {
        let moved = remap(Path::new(path), &r.from, &r.to);
        if moved != Path::new(path) {
            *v = toml::Value::String(moved.to_string_lossy().into_owned());
        }
    }
}
pub(super) fn new_manifest(r: &Record) -> Result<String> {
    let original = Manifest::parse(&r.original, &r.id).map_err(|e| invalid(&r.to, e))?;
    if !matches!(original.source,Source::Local{ref path} if path==&r.from)
        || original.migrate == Some(false)
        || original.com != r.com
    {
        return Err(invalid(&r.to, "原清单和迁移记录不符"));
    }
    let mut doc: toml::Table =
        toml::from_str(&r.original).map_err(|e: toml::de::Error| invalid(&r.to, e.message()))?;
    let source = doc["source"].as_table_mut().unwrap();
    source.remove("path");
    source.insert("kind".into(), "copy".into());
    doc.insert(
        "migrated_from".into(),
        r.from.to_string_lossy().into_owned().into(),
    );
    let run = doc["run"].as_table_mut().unwrap();
    run.insert(
        "cwd".into(),
        remap(&original.run.cwd, &r.from, Path::new("app"))
            .to_string_lossy()
            .into_owned()
            .into(),
    );
    fn paths(table: &mut toml::Table, r: &Record) {
        for key in ["program", "process", "path"] {
            if let Some(v) = table.get_mut(key) {
                move_value(v, r)
            }
        }
        if let Some(args) = table.get_mut("args").and_then(toml::Value::as_array_mut) {
            for v in args {
                move_value(v, r)
            }
        }
    }
    paths(run, r);
    for section in ["toggle", "config", "action"] {
        if let Some(entries) = doc.get_mut(section).and_then(toml::Value::as_array_mut) {
            for entry in entries {
                let table = entry.as_table_mut().unwrap();
                paths(table, r);
                if let Some(name) = table
                    .get_mut("autostart")
                    .and_then(|a| a.get_mut("schtask"))
                    && let Some(task) = r.survey.tasks.iter().find(|t| {
                        name.as_str().is_some_and(|s| {
                            s.trim_start_matches('\\')
                                .eq_ignore_ascii_case(t.old_name.trim_start_matches('\\'))
                        })
                    })
                {
                    if task.reused {
                        table.insert(
                            "autostart".into(),
                            toml::Value::Table(toml::Table::from_iter([(
                                "aineo".into(),
                                r.id.clone().into(),
                            )])),
                        );
                    } else {
                        *name = task.new_name.clone().into();
                    }
                }
            }
        }
    }
    let text =
        toml::to_string_pretty(&doc).map_err(|e| invalid(&r.to, format!("无法更新清单：{e}")))?;
    Manifest::parse(&text, &r.id).map_err(|e| invalid(&r.to, e))?;
    Ok(text)
}
pub(super) fn read_record(app: &App) -> Result<Record> {
    let path = app.dir.join("migration.json");
    let r: Record = serde_json::from_str(&read(&path)?)
        .map_err(|e| invalid(&path, format!("无法读取迁移记录：{e}")))?;
    validate(app, &r)?;
    Ok(r)
}
pub(super) fn validate(app: &App, r: &Record) -> Result<()> {
    if r.version != 1
        || app.manifest.id != r.id
        || r.to.as_os_str() != app.dir.join("app").as_os_str()
        || app.manifest.source != Source::Copy
        || app.manifest.migrated_from.as_deref().map(Path::as_os_str) != Some(r.from.as_os_str())
    {
        return Err(invalid(&app.dir, "迁移记录与当前软件不匹配"));
    }
    check_roots(&r.from, &app.dir)?;
    verified_backup(r)?;
    if read(&app.dir.join("aineo.toml"))? != new_manifest(r)? {
        return Err(invalid(
            &app.dir,
            "迁移后清单已修改，请先核对修改，避免还原覆盖",
        ));
    }
    Ok(())
}
