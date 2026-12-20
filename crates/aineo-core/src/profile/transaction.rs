use super::*;
use crate::{
    activity,
    manifest::{Apply, ConfigFile},
    prefs,
    registry::{checked_child, io_error},
    toggle::SystemHost,
};
use sha2::{Digest, Sha256};
use std::{fs, path::PathBuf, time::SystemTime};

#[derive(Debug, Serialize)]
pub struct Applied {
    pub changed: usize,
    pub needs_restart: bool,
}
#[derive(Serialize, Deserialize)]
struct Undo {
    name: String,
    time: u64,
    backups: BTreeMap<String, Option<String>>,
    toggles: BTreeMap<String, Value>,
    written: BTreeMap<String, String>,
}

fn digest(text: &str) -> String {
    hex::encode(Sha256::digest(text.as_bytes()))
}

// 同一把锁保护整个批次。快照与写入前的备份同源，也覆盖原先不存在的文件和撤回记录。
#[derive(Default)]
struct Changes(Vec<(PathBuf, Option<String>)>);
impl Changes {
    fn replace(&mut self, path: &Path, text: Option<&str>) -> Result<()> {
        checked_child(path)?;
        let old = settings::read(path)?;
        restore(path, text)?;
        self.0.push((path.into(), old));
        Ok(())
    }
}
fn restore(path: &Path, text: Option<&str>) -> Result<()> {
    match text {
        Some(text) => prefs::atomic_write(path, text),
        None => fs::remove_file(path).map_err(io_error(path)),
    }
}

fn transaction<T>(
    home: &Home,
    id: &str,
    action: &str,
    operation: impl FnOnce(&App, &Path, &mut Changes) -> Result<T>,
) -> Result<T> {
    let mut changes = Changes::default();
    let mut guard = None;
    let result = activity::tracked(home, id, action, "", || {
        let app = registry::info(home, id)?;
        guard = Some(settings::lock(&app)?);
        let path = app.dir.join("profile-undo.json");
        checked_child(&path)?;
        operation(&app, &path, &mut changes)
    });
    // 动态追加失败也要恢复，且恢复某个文件失败时仍继续处理其余文件。
    result.map_err(|error| {
        let mut errors = vec![];
        for (path, old) in changes.0.into_iter().rev() {
            if let Err(e) = checked_child(&path).and_then(|_| restore(&path, old.as_deref())) {
                errors.push(e.to_string());
            }
        }
        if errors.is_empty() {
            error
        } else {
            invalid(
                &home.apps_dir().join(id),
                format!("{error}；恢复失败：{}", errors.join("；")),
            )
        }
    })
}

struct Batch<'a> {
    config: &'a ConfigFile,
    mode: Apply,
    edits: Vec<(&'a Setting, &'a Value)>,
}

// 清单可以用多个 ID 指向同一份文件，以实际路径分组并保留清单顺序。
fn batches<'a>(app: &'a App, wanted: &BTreeMap<&String, &'a Value>) -> Result<Vec<Batch<'a>>> {
    let mut groups: Vec<Batch> = vec![];
    let mut indices = BTreeMap::new();
    for c in &app.manifest.config {
        for s in app.manifest.setting.iter().filter(|s| s.config == c.id) {
            let Some(value) = wanted.get(&s.id) else {
                continue;
            };
            let path = settings::config_path(app, c)?;
            let index = *indices.entry(path.clone()).or_insert_with(|| {
                groups.push(Batch {
                    config: c,
                    mode: Apply::Hot,
                    edits: vec![],
                });
                groups.len() - 1
            });
            let group = &mut groups[index];
            if c.format != group.config.format {
                return Err(invalid(&path, "同一配置文件声明了不同格式"));
            }
            if s.apply.unwrap_or(c.apply) == Apply::Restart {
                group.mode = Apply::Restart;
            }
            group.edits.push((s, value));
        }
    }
    Ok(groups)
}

pub fn apply(home: &Home, id: &str, p: &Profile) -> Result<Applied> {
    transaction(home, id, "apply_profile", |app, path, changes| {
        let rows = compare(app, p)?;
        let mut result = Applied {
            changed: 0,
            needs_restart: false,
        };
        let mut undo = Undo {
            name: p.name.clone(),
            time: SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .map_err(|e| invalid(path, format!("获取时间失败：{e}")))?
                .as_secs(),
            backups: BTreeMap::new(),
            toggles: BTreeMap::new(),
            written: BTreeMap::new(),
        };
        let mut wanted = BTreeMap::new();
        for row in rows.iter().filter(|r| r.status == "change") {
            if let Some(target) = &row.target {
                if target != &row.key {
                    undo.toggles.insert(row.key.clone(), row.current.clone());
                }
                wanted.insert(target, &row.wanted);
                result.changed += 1;
            }
        }
        if wanted.is_empty() {
            return Ok(result);
        }
        for Batch {
            config: c,
            mode,
            edits,
        } in batches(app, &wanted)?
        {
            let mut original = None;
            let outcome = settings::write_locked(home, &SystemHost, app, c, mode, |file, old| {
                let mut text = old.map(str::to_owned);
                for (s, value) in edits {
                    text = Some(
                        settings::parse(file, c, text.as_deref())?
                            .edit(s, value.clone(), text.as_deref())
                            .map_err(|e| invalid(file, e))?,
                    );
                }
                let text = text.ok_or_else(|| invalid(file, "缺少待写入的设置项"))?;
                original = Some((file.to_owned(), old.map(str::to_owned)));
                undo.written.insert(c.id.clone(), digest(&text));
                Ok(text)
            })?;
            if let Some(snapshot) = original {
                changes.0.push(snapshot);
            }
            result.needs_restart |= outcome.needs_restart;
            undo.backups
                .insert(c.id.clone(), outcome.backup.map(|b| b.name));
        }
        let json = serde_json::to_string_pretty(&undo)
            .map_err(|e| invalid(path, format!("无法生成撤回记录：{e}")))?;
        changes.replace(path, Some(&json))?;
        Ok(result)
    })
}

fn load(path: &Path) -> Result<Option<Undo>> {
    checked_child(path)?;
    settings::read(path)?
        .map(|text| {
            serde_json::from_str(&text).map_err(|e| invalid(path, format!("撤回记录损坏：{e}")))
        })
        .transpose()
}

pub fn last(home: &Home, id: &str) -> Result<Option<String>> {
    let app = registry::info(home, id)?;
    Ok(load(&app.dir.join("profile-undo.json"))?.map(|u| u.name))
}

pub fn undo(home: &Home, id: &str) -> Result<()> {
    transaction(home, id, "undo_profile", |app, path, changes| {
        let undo = load(path)?.ok_or_else(|| invalid(path, "没有可撤回的方案"))?;
        let mut files = vec![];
        for (config, name) in undo.backups {
            let c = settings::config(app, &config)?;
            let file = settings::config_path(app, c)?;
            let text = fs::read_to_string(&file).map_err(io_error(&file))?;
            if undo.written.get(&config) != Some(&digest(&text)) {
                return Err(invalid(&file, "套用后文件已被修改，为保留后续编辑无法撤回"));
            }
            let old = if let Some(name) = name {
                let backup = crate::backup::list(home, id, &config)?
                    .into_iter()
                    .find(|b| b.name == name)
                    .ok_or_else(|| {
                        invalid(path, format!("没有「{config}」的配置备份「{name}」"))
                    })?;
                let src = app.dir.join("backups").join(&config).join(backup.name);
                let raw = fs::read_to_string(&src).map_err(io_error(&src))?;
                settings::parse(&src, c, Some(&raw))?;
                Some(raw)
            } else {
                None
            };
            files.push((file, old));
        }
        for (file, old) in files {
            changes.replace(&file, old.as_deref())?;
        }
        changes.replace(path, None)
    })
}

pub(crate) fn pinned(app: &App, config: &str, name: &str) -> Result<bool> {
    Ok(load(&app.dir.join("profile-undo.json"))?
        .is_some_and(|u| u.backups.get(config).and_then(|b| b.as_deref()) == Some(name)))
}
