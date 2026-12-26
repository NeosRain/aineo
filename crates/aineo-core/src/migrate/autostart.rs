//! 接管只替换任务，不移动本体。管理员重新从登记和任务快照构造步骤。
use super::*;
use crate::manifest::{Autostart, Control};

#[derive(Serialize, Deserialize)]
pub(super) struct State {
    pub enabled: bool,
    pub task: Option<Task>,
    pub original: Option<String>,
}

fn state(app: &App) -> Result<State> {
    let path = app.dir.join("autostart.json");
    serde_json::from_str(&read(&path)?).map_err(|e| {
        invalid(
            &path,
            format!("软件「{}」自启记录无效：{e}", app.manifest.id),
        )
    })
}

/// 只有接管记录指向本软件的最高权限任务时，才经任务交接启停。
pub(crate) fn admin_task(app: &App) -> Result<Option<String>> {
    let path = app.dir.join("autostart.json");
    if checked_child(&path)?.is_none() {
        return Ok(None);
    }
    let Some(task) = state(app)?.task.filter(|task| task.admin) else {
        return Ok(None);
    };
    let name = format!(r"\aineo\{}", app.manifest.id);
    if !task.new_name.eq_ignore_ascii_case(&name) {
        return Err(invalid(
            &path,
            format!("软件「{}」的接管任务不符", app.manifest.id),
        ));
    }
    Ok(Some(name))
}

pub(crate) fn enabled(app: &App) -> Result<bool> {
    Ok(state(app)?.enabled)
}

pub(crate) fn set_enabled(app: &App, on: bool) -> Result<()> {
    let _lock = lock(&app.dir)?;
    let path = app.dir.join("autostart.json");
    // 只替换标记，避免重新序列化备份时丢失其他版本增加的字段。
    let mut data: serde_json::Value = serde_json::from_str(&read(&path)?).map_err(|e| {
        invalid(
            &path,
            format!("软件「{}」自启记录无效：{e}", app.manifest.id),
        )
    })?;
    if !data["enabled"].is_boolean() {
        return Err(invalid(&path, "自启记录缺少布尔字段 enabled"));
    }
    data["enabled"] = on.into();
    replace(&path, &encode(&path, &data)?)
}

// 迁移生成的清单沿用 schtask，旧版本没有自启记录，继续操作计划任务。
pub(crate) fn managed(app: &App, source: &Autostart) -> Result<bool> {
    match source {
        Autostart::Aineo(_) => Ok(true),
        Autostart::Schtask(name)
            if name.eq_ignore_ascii_case(&format!(r"\aineo\{}", app.manifest.id)) =>
        {
            Ok(checked_child(&app.dir.join("autostart.json"))?.is_some())
        }
        _ => Ok(false),
    }
}

fn task_name(t: &crate::manifest::Toggle) -> Option<String> {
    if let Some(Autostart::Schtask(name)) = &t.autostart
        && t.controls.contains(&Control::Autostart)
    {
        Some(format!(r"\{}", name.trim_start_matches('\\')))
    } else {
        None
    }
}

fn rewritten(original: &str, id: &str, name: &str, path: &Path) -> Result<String> {
    let manifest = Manifest::parse(original, id).map_err(|e| invalid(path, e))?;
    let mut doc = original
        .parse::<toml_edit::DocumentMut>()
        .map_err(|e| invalid(path, e.message()))?;
    let tables = doc
        .get_mut("toggle")
        .and_then(|item| item.as_array_of_tables_mut())
        .ok_or_else(|| invalid(path, "找不到计划任务开关"))?;
    let mut matched = false;
    for (table, t) in tables.iter_mut().zip(&manifest.toggle) {
        if task_name(t).is_some_and(|s| s.eq_ignore_ascii_case(name)) {
            let mut item = toml_edit::InlineTable::new();
            item.insert("aineo", id.into());
            table["autostart"] = toml_edit::value(item);
            matched = true;
        }
    }
    if !matched {
        return Err(invalid(path, "清单与接管任务不符"));
    }
    let text = doc.to_string();
    Manifest::parse(&text, id).map_err(|e| invalid(path, e))?;
    Ok(text)
}

pub(crate) fn takeover(home: &Home, id: &str, key: Option<&str>) -> Result<()> {
    takeover_with(home, id, key, &mut Windows)
}

pub(super) fn takeover_with(
    home: &Home,
    id: &str,
    key: Option<&str>,
    host: &mut dyn Host,
) -> Result<()> {
    let _lock = lock(&registry::info(home, id)?.dir)?;
    let app = registry::info(home, id)?;
    let mut names = app
        .manifest
        .toggle
        .iter()
        .filter(|t| key.is_none_or(|k| t.id == k))
        .filter_map(task_name);
    let name = names
        .next()
        .ok_or_else(|| invalid(&app.dir, format!("软件「{id}」没有可接管的计划任务")))?;
    if names.any(|other| !other.eq_ignore_ascii_case(&name)) {
        return Err(invalid(&app.dir, "有多个计划任务，请指定开关"));
    }
    let r = request(&app, host, Some(&name))?;
    host.elevate(&r, Mode::Takeover)
}

pub(super) fn request(app: &App, host: &dyn Host, name: Option<&str>) -> Result<Record> {
    let id = &app.manifest.id;
    let path = app.dir.join("autostart.json");
    let manifest = app.dir.join("aineo.toml");
    let current = read(&manifest)?;
    let (task, original) = if let Some(name) = name {
        if checked_child(&path)?.is_some()
            || app.manifest.migrated_from.is_some()
            || checked_child(&app.dir.join("migration.json"))?.is_some()
        {
            return Err(invalid(&path, "已有自启或迁移记录，请先还原"));
        }
        rewritten(&current, id, name, &manifest)?;
        (host.export(name, id)?, current)
    } else {
        let data = state(app)?;
        let missing = || invalid(&path, "接管记录缺少原任务或清单");
        let task = data.task.ok_or_else(missing)?;
        let original = data.original.ok_or_else(missing)?;
        if rewritten(&original, id, &task.old_name, &manifest)? != current {
            return Err(invalid(&manifest, "接管后清单已修改，拒绝覆盖，请先核对"));
        }
        (task, original)
    };
    if !task.admin
        || task.reused
        || task.enabled.is_none()
        || task.new_name != format!(r"\aineo\{id}")
    {
        return Err(invalid(&path, "接管任务与软件不符"));
    }
    let from = match &app.manifest.source {
        Source::Local { path } => {
            let root = registry::canonicalize(path).map_err(io_error(path))?;
            check_roots(&root, &app.dir)?;
            root
        }
        _ => app.dir.join("app"),
    };
    if !checked_child(&from)?.is_some_and(|m| m.is_dir()) {
        return Err(invalid(&from, "找不到软件本体"));
    }
    Ok(Record {
        version: 1,
        id: id.clone(),
        migrated_at: 0,
        from,
        to: app.dir.join("app"),
        old_removed: false,
        original,
        fingerprint: String::new(),
        com: vec![],
        survey: Survey {
            tasks: vec![task],
            ..Default::default()
        },
    })
}

pub(super) fn admin_takeover(host: &mut dyn Host, app: &App, r: &Record, mode: Mode) -> Result<()> {
    let reverse = mode == Mode::Release;
    let path = app.dir.join("autostart.json");
    let manifest = app.dir.join("aineo.toml");
    let [task] = r.survey.tasks.as_slice() else {
        return Err(invalid(&path, "接管只允许一个任务"));
    };
    let expected = request(app, host, (!reverse).then_some(&task.old_name))?;
    if encode(&path, &expected)? != encode(&path, r)? {
        return Err(invalid(&path, "授权期间清单或任务发生变化"));
    }
    let updated = rewritten(&r.original, &r.id, &task.old_name, &manifest)?;
    let data = State {
        enabled: task.enabled.unwrap(),
        task: Some(task.clone()),
        original: Some(r.original.clone()),
    };
    if !reverse {
        write_new(&path, &encode(&path, &data)?)?;
    }
    let change = (|| {
        let done = apply(host, r, true, mode)?;
        let commit = read(&manifest).and_then(|current| {
            let expected = if reverse { &updated } else { &r.original };
            if &current != expected {
                return Err(invalid(&manifest, "接管期间清单已修改，拒绝覆盖"));
            }
            if reverse {
                replace(&manifest, r.original.as_bytes())?;
                unlink(&path)
                    .map_err(|e| rollback(&manifest, e, replace(&manifest, updated.as_bytes())))
            } else {
                replace(&manifest, updated.as_bytes())
            }
        });
        commit.map_err(|e| undo(host, r, done, e))
    })();
    if !reverse && let Err(e) = change {
        return Err(rollback(&path, e, unlink(&path)));
    }
    change
}

// enabled 可以由开关修改。原 XML 和接管前清单必须仍与迁移时一致。
pub(super) fn verified_backup(r: &Record) -> Result<Option<String>> {
    let Some(task) = r.survey.tasks.first().filter(|t| t.enabled.is_some()) else {
        return Ok(None);
    };
    let path = r.dir().join("autostart.json");
    let backup = read(&path)?;
    let data: State = serde_json::from_str(&backup)
        .map_err(|e| invalid(&path, format!("无法读取自启记录：{e}")))?;
    let mut expected = task.clone();
    expected.reused = false;
    if data.task.as_ref() != Some(&expected)
        || data.original.as_ref() != task.reused.then_some(&r.original)
    {
        return Err(invalid(&path, "自启备份与迁移记录不符，拒绝覆盖"));
    }
    Ok(Some(backup))
}

pub(super) fn finish_restore(r: &Record) -> Result<()> {
    let Some(backup) = verified_backup(r)? else {
        return unlink(&r.path());
    };
    let path = r.dir().join("autostart.json");
    unlink(&path)?;
    unlink(&r.path()).map_err(|e| rollback(&path, e, write_new(&path, backup.as_bytes())))
}
