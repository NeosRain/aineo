use super::*;

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq)]
pub(super) enum Mode {
    UndoMove,
    UndoRestore,
    Takeover,
    Release,
    Move,
    Restore,
    /// 仅从已登记的本体复制到已删除的原目录，路径不能由调用方指定。
    RestoreCopy,
    Remove,
}

#[derive(Serialize, Clone)]
pub(super) struct Action {
    pub exe: PathBuf,
    pub args: String,
}

// 步骤不从外部文件反序列化，始终由校验后的记录生成。
#[derive(Serialize)]
#[serde(tag = "op", content = "data")]
pub(super) enum Step {
    Link {
        link: Shortcut,
        previous: PathBuf,
    },
    Key {
        name: String,
        value: String,
        kind: String,
    },
    Create {
        task: Task,
        forward: bool,
        action: Option<Action>,
        from: PathBuf,
        to: PathBuf,
    },
    Delete {
        name: String,
        root: PathBuf,
        action: Option<Action>,
        xml: Option<String>,
    },
    Com {
        path: PathBuf,
        register: bool,
    },
}
type Pair = (Step, Step);
fn run_value(key: &RunKey, r: &Record) -> Result<String> {
    let old = r.from.to_string_lossy();
    let line = key.old.trim_start();
    let quoted = line.starts_with('"');
    let cmd = if quoted { &line[1..] } else { line };
    if !matches!(key.kind.as_str(), "REG_SZ" | "REG_EXPAND_SZ")
        || cmd.split(['\\', '/']).any(|segment| segment == "..")
        || !cmd.get(..old.len()).is_some_and(|s| {
            s.replace('/', "\\")
                .eq_ignore_ascii_case(&old.replace('/', "\\"))
        })
        || !cmd[old.len()..].starts_with(['\\', '/'])
    {
        return Err(invalid(
            &r.from,
            format!("无法安全改写自启项「{}」", key.name),
        ));
    }
    let rest = &cmd[old.len()..];
    if quoted {
        return Ok(format!("\"{}{rest}", r.to.display()));
    }
    let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
    Ok(format!(
        "\"{}{}\"{}",
        r.to.display(),
        &rest[..end],
        &rest[end..]
    ))
}
fn pairs(r: &Record, admin: bool, mode: Mode) -> Result<Vec<Pair>> {
    let reverse = matches!(
        mode,
        Mode::Restore | Mode::RestoreCopy | Mode::Release | Mode::UndoMove
    );
    let mut list = Vec::new();
    for s in r.survey.shortcuts.iter().filter(|s| s.public == admin) {
        if !s.target.starts_with(&r.from)
            || s.target
                .components()
                .any(|c| c == std::path::Component::ParentDir)
        {
            return Err(invalid(&s.path, "快捷方式目标越界"));
        }
        let mut new = s.clone();
        new.target = remap(&s.target, &r.from, &r.to);
        new.workdir = remap(&s.workdir, &r.from, &r.to);
        let forward = Step::Link {
            link: new.clone(),
            previous: s.target.clone(),
        };
        let back = Step::Link {
            link: s.clone(),
            previous: new.target,
        };
        list.push((forward, back));
    }
    for (index, t) in r.survey.tasks.iter().enumerate() {
        if t.admin != admin || (t.reused && matches!(mode, Mode::Move | Mode::UndoMove)) {
            continue;
        }
        let suffix = if index == 0 {
            String::new()
        } else {
            format!("-{}", index + 1)
        };
        if t.new_name != format!(r"\aineo\{}{suffix}", r.id)
            || !t.old_name.starts_with('\\')
            || t.old_name.eq_ignore_ascii_case(&t.new_name)
        {
            return Err(invalid(&r.to, "计划任务名称无效"));
        }
        let root = r
            .dir()
            .ancestors()
            .nth(2)
            .ok_or_else(|| invalid(r.dir(), "找不到根目录"))?;
        let action = t.enabled.map(|_| Action {
            exe: root.join("aineo.exe"),
            args: format!("autostart {}", r.id),
        });
        let create = |forward| Step::Create {
            action: action.clone(),
            task: t.clone(),
            forward,
            from: r.from.clone(),
            to: r.to.clone(),
        };
        list.push((
            create(true),
            Step::Delete {
                name: t.new_name.clone(),
                root: r.to.clone(),
                action: action.clone(),
                xml: None,
            },
        ));
        list.push((
            Step::Delete {
                name: t.old_name.clone(),
                root: r.from.clone(),
                action: None,
                xml: Some(t.old_xml.clone()),
            },
            create(false),
        ));
    }
    if !admin {
        for k in &r.survey.run_keys {
            let key = |value| Step::Key {
                name: k.name.clone(),
                value,
                kind: k.kind.clone(),
            };
            list.push((key(run_value(k, r)?), key(k.old.clone())));
        }
    } else {
        check_dlls(&r.from, &r.com)?;
        check_dlls(&r.to, &r.com)?;
        for c in &r.com {
            let old = |register| Step::Com {
                path: r.from.join(&c.dll),
                register,
            };
            let new = |register| Step::Com {
                path: r.to.join(&c.dll),
                register,
            };
            list.push((old(false), old(true)));
            list.push((new(true), new(false)));
        }
    }
    if reverse {
        list.reverse();
        for (step, undo) in &mut list {
            std::mem::swap(step, undo)
        }
    }
    Ok(list)
}
pub(super) fn undo(
    host: &mut dyn Host,
    r: &Record,
    done: Vec<Step>,
    mut error: registry::Error,
) -> registry::Error {
    for step in done.into_iter().rev() {
        error = rollback(r.dir(), error, host.apply(&step))
    }
    error
}
pub(super) fn apply(host: &mut dyn Host, r: &Record, admin: bool, mode: Mode) -> Result<Vec<Step>> {
    let mut done = Vec::new();
    for (step, inverse) in pairs(r, admin, mode)? {
        if let Err(e) = host.apply(&step) {
            let path = match &step {
                Step::Link { link, .. } => link.path.as_path(),
                Step::Com { path, .. } => path.as_path(),
                _ => r.dir(),
            };
            let err = invalid(path, format!("软件「{}」系统设置变更失败：{e}", r.id));
            return Err(undo(host, r, done, err));
        }
        done.push(inverse);
    }
    Ok(done)
}
pub(super) fn admin_steps(host: &mut dyn Host, app: &App, r: &Record, mode: Mode) -> Result<()> {
    if matches!(mode, Mode::Takeover | Mode::Release) {
        return admin_takeover(host, app, r, mode);
    }
    validate(app, r)?;
    let record = app.dir.join("migration.json");
    // 还原复制和删除只能使用正式记录，不能使用迁移中的临时文件。
    let path = if matches!(mode, Mode::Move | Mode::UndoMove) && checked_child(&record)?.is_none() {
        app.dir.join(".migration.pending")
    } else {
        record
    };
    if read(&path)?.as_bytes() != encode(&path, r)? {
        return Err(invalid(&path, "管理员步骤与迁移记录不符"));
    }
    if mode == Mode::Remove {
        if !host.protected(&r.from) {
            return Err(invalid(&r.from, "不允许提权删除此目录"));
        }
        return delete_original(host, r);
    }
    if mode == Mode::RestoreCopy {
        if !r.old_removed || checked_child(&r.from)?.is_some() {
            return Err(invalid(&r.from, "原目录未删除或已重新出现，不能提权覆盖"));
        }
        let payload = app.dir.join("app");
        let copied = host.copy(&payload, &r.from)?;
        // 组件登记与任务恢复必须在文件就位后执行。失败时只撤销这一批创建且未改动的目录。
        if let Err(e) = apply(host, r, true, mode) {
            return Err(rollback(&r.from, e, remove_copy(host, r, &copied)));
        }
        return Ok(());
    }
    registry::check_tree(&r.to)?;
    registry::check_tree(&r.from)?;
    apply(host, r, true, mode).map(|_| ())
}
pub(super) fn remove_copy(host: &dyn Host, r: &Record, copied: &str) -> Result<()> {
    if fingerprint(&r.from)? != copied {
        return Err(invalid(&r.from, "还原后文件发生变化，已保留原目录"));
    }
    host.remove(&r.from)
}
pub(super) fn transaction(
    host: &mut dyn Host,
    r: &Record,
    mode: Mode,
    commit: impl FnOnce() -> Result<()>,
) -> Result<()> {
    let reverse = mode != Mode::Move;
    let admin = r.admin(mode) || mode == Mode::RestoreCopy;
    let done = apply(host, r, false, mode)?;
    if admin && let Err(e) = host.elevate(r, mode) {
        return Err(undo(host, r, done, e));
    }
    if let Err(mut e) = commit() {
        if r.admin(mode) {
            e = rollback(
                r.dir(),
                e,
                host.elevate(
                    r,
                    if reverse {
                        Mode::UndoRestore
                    } else {
                        Mode::UndoMove
                    },
                ),
            )
        }
        return Err(undo(host, r, done, e));
    }
    Ok(())
}
