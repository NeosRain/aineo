//! 迁移仅处理原地登记的软件。预演只读，执行时重新检查。
use crate::{
    home::Home,
    launch,
    manifest::{Component, Manifest, Source},
    registry::{self, App, Result, checked_child, invalid, io_error},
    toggle,
};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    time::SystemTime,
};
mod autostart;
use autostart::*;
pub(crate) use autostart::{admin_task, enabled, managed, set_enabled, takeover};
mod files;
mod steps;
mod system;
use files::*;
use steps::*;
use system::Windows;
pub use system::elevated;

pub fn plan(home: &Home, id: &str) -> Result<MigrationPlan> {
    plan_with(home, id, &Windows)
}
pub fn run(home: &Home, id: &str) -> Result<MigrationPlan> {
    run_with(home, id, &mut Windows, true)
}
pub fn restore(home: &Home, id: &str) -> Result<()> {
    restore_with(home, id, &mut Windows, true).map(|_| ())
}
pub fn remove_old(home: &Home, id: &str) -> Result<()> {
    remove_with(home, id, &mut Windows)
}
pub fn teardown(home: &Home, restore: bool) -> Result<Option<PathBuf>> {
    let note = teardown_with(home, restore, &mut Windows, &toggle::SystemHost)?;
    #[cfg(windows)]
    {
        let exe = std::env::current_exe().map_err(io_error(Path::new("aineo")))?;
        crate::setup::uninstall(&crate::home::resolve_home(None, &exe))?;
    }
    Ok(note)
}

/// 远程调用不能弹 UAC。
pub fn run_unattended(home: &Home, id: &str) -> Result<MigrationPlan> {
    run_with(home, id, &mut Windows, false)
}
pub fn restore_unattended(home: &Home, id: &str) -> Result<()> {
    restore_with(home, id, &mut Windows, false).map(|_| ())
}
#[cfg(test)]
pub(crate) mod tests;

#[derive(Debug, Serialize)]
pub struct MigrationPlan {
    pub id: String,
    pub from: PathBuf,
    pub to: PathBuf,
    pub migrated_from: Option<PathBuf>,
    pub reason: Option<String>,
    pub needs_admin: bool,
    pub remove_needs_admin: bool,
    pub shortcuts: Vec<PathBuf>,
    pub tasks: Vec<(String, String)>,
    pub run_keys: Vec<String>,
    pub com: Vec<Component>,
}

#[derive(Clone, Serialize, Deserialize)]
struct Shortcut {
    path: PathBuf,
    target: PathBuf,
    workdir: PathBuf,
    args: String,
    public: bool,
}
#[derive(Clone, Serialize, Deserialize)]
struct RunKey {
    name: String,
    old: String,
    kind: String,
}
#[derive(Clone, PartialEq, Serialize, Deserialize)]
struct Task {
    old_name: String,
    old_xml: String,
    new_name: String,
    admin: bool,
    // 旧迁移记录没有此字段，保留旧任务动作及删除校验。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    enabled: Option<bool>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    reused: bool,
}
#[derive(Clone, Default, Serialize, Deserialize)]
struct Survey {
    installed: bool,
    shortcuts: Vec<Shortcut>,
    tasks: Vec<Task>,
    run_keys: Vec<RunKey>,
}
#[derive(Serialize, Deserialize)]
struct Record {
    version: u8,
    id: String,
    migrated_at: u64,
    from: PathBuf,
    to: PathBuf,
    old_removed: bool,
    original: String,
    fingerprint: String,
    com: Vec<Component>,
    #[serde(flatten)]
    survey: Survey,
}

impl Record {
    fn dir(&self) -> &Path {
        self.to.parent().expect("已校验的本体目录")
    }
    fn path(&self) -> PathBuf {
        self.dir().join("migration.json")
    }
    fn admin(&self, mode: Mode) -> bool {
        self.survey.admin(mode != Mode::Move) || !self.com.is_empty()
    }
}
impl Survey {
    fn admin(&self, restoring: bool) -> bool {
        self.shortcuts.iter().any(|s| s.public)
            || self
                .tasks
                .iter()
                .any(|t| t.admin && (restoring || !t.reused))
    }
}
trait Host {
    fn protected(&self, path: &Path) -> bool {
        protected(path)
    }
    fn processes(&self) -> &dyn toggle::Host;
    fn survey(&self, from: &Path, id: &str) -> Result<Survey>;
    fn export(&self, name: &str, id: &str) -> Result<Task>;
    fn desktop(&self) -> Result<PathBuf>;
    fn apply(&mut self, step: &Step) -> Result<()>;
    fn elevate(&mut self, r: &Record, mode: Mode) -> Result<()>;
    fn copy(&self, from: &Path, to: &Path) -> Result<String> {
        copy_verified(from, to)
    }
    fn remove(&self, path: &Path) -> Result<()> {
        registry::check_tree(path)?;
        registry::remove_tree(path)
    }
}
fn now(path: &Path) -> Result<u64> {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|t| t.as_secs())
        .map_err(|e| invalid(path, format!("无法获取迁移时间：{e}")))
}
fn stopped(home: &Home, id: &str, host: &dyn Host) -> Result<()> {
    if launch::try_status_with_host(home, host.processes(), id)?.is_running() {
        return Err(invalid(
            &home.apps_dir().join(id),
            format!("请先关闭正在运行的软件「{id}」"),
        ));
    }
    Ok(())
}

pub(crate) fn lock(dir: &Path) -> Result<fs::File> {
    let path = dir.join("migration.lock");
    checked_child(&path)?;
    let file = fs::File::options()
        .create(true)
        .read(true)
        .write(true)
        .truncate(false)
        .open(&path)
        .map_err(io_error(&path))?;
    file.try_lock()
        .map_err(|e| invalid(&path, format!("软件正在迁移或无法加锁：{e}")))?;
    Ok(file)
}

pub(crate) fn if_present(dir: &Path) -> Result<Option<fs::File>> {
    if checked_child(&dir.join("migration.lock"))?.is_some() {
        lock(dir).map(Some)
    } else {
        Ok(None)
    }
}

fn check_original(r: &Record, host: &dyn Host) -> Result<()> {
    if !r.old_removed {
        let original = App {
            dir: r.dir().to_owned(),
            manifest: Manifest::parse(&r.original, &r.id).map_err(|e| invalid(&r.from, e))?,
        };
        if launch::external_process(&original, host.processes())?.is_some() {
            return Err(invalid(
                &r.from,
                format!("请先关闭从原位置启动的软件「{}」", r.id),
            ));
        }
    }
    Ok(())
}
fn inspect(home: &Home, app: &App, host: &dyn Host) -> Result<(MigrationPlan, Survey)> {
    let m = &app.manifest;
    let id = &m.id;
    let to = app.dir.join("app");
    let mut survey = Survey::default();
    let mut restore_copy = false;
    let mut from = m.migrated_from.clone().unwrap_or_else(|| to.clone());
    let mut reason = None;
    if let Source::Local { path } = &m.source {
        from = path.clone();
        if m.migrate == Some(false) {
            reason = Some("清单禁止迁移".into());
        } else if checked_child(&to)?.is_some()
            || checked_child(&app.dir.join("migration.json"))?.is_some()
            || m.migrated_from.is_some()
        {
            reason = Some("目标目录或迁移记录已存在".into());
        } else {
            from = registry::canonicalize(path).map_err(io_error(path))?;
            check_roots(&from, &app.dir)?;
            if !from.is_dir()
                || !m.run.cwd.starts_with(&from)
                || m.run
                    .cwd
                    .components()
                    .any(|p| p == std::path::Component::ParentDir)
            {
                reason = Some("入口工作目录不在原软件文件夹内".into());
            } else {
                survey = host.survey(&from, id)?;
                if survey.installed {
                    reason = Some("安装版软件不建议迁移".into())
                } else if launch::try_status_with_host(home, host.processes(), id)?.is_running() {
                    reason = Some(format!("请先关闭正在运行的软件「{id}」"));
                } else {
                    check_dlls(&from, &m.com)?;
                }
            }
        }
    } else if m.migrated_from.is_some() {
        let record = read_record(app)?;
        restore_copy = record.old_removed && host.protected(&record.from);
        survey = record.survey;
    } else {
        reason = Some("仅原地登记的免安装软件可以迁移".into());
    }
    let plan = MigrationPlan {
        id: id.clone(),
        remove_needs_admin: host.protected(&from),
        from,
        to,
        reason,
        migrated_from: m.migrated_from.clone(),
        needs_admin: restore_copy || survey.admin(m.migrated_from.is_some()) || !m.com.is_empty(),
        shortcuts: survey.shortcuts.iter().map(|s| s.path.clone()).collect(),
        tasks: survey
            .tasks
            .iter()
            .map(|t| (t.old_name.clone(), t.new_name.clone()))
            .collect(),
        run_keys: survey.run_keys.iter().map(|v| v.name.clone()).collect(),
        com: m.com.clone(),
    };
    Ok((plan, survey))
}
fn plan_with(home: &Home, id: &str, host: &dyn Host) -> Result<MigrationPlan> {
    Ok(inspect(home, &registry::info(home, id)?, host)?.0)
}
fn require_local(dir: &Path, admin: bool, interactive: bool) -> Result<()> {
    if admin && !interactive {
        return Err(invalid(dir, "需要管理员权限，请本人在桌面或 CLI 操作"));
    }
    Ok(())
}
fn run_with(
    home: &Home,
    id: &str,
    host: &mut dyn Host,
    interactive: bool,
) -> Result<MigrationPlan> {
    let _lock = lock(&registry::info(home, id)?.dir)?;
    let app = registry::info(home, id)?;
    let (plan, mut survey) = inspect(home, &app, host)?;
    if let Some(reason) = &plan.reason {
        return Err(invalid(&app.dir, reason));
    }
    if plan.migrated_from.is_some() {
        return Err(invalid(&app.dir, "已经迁移"));
    }
    require_local(&app.dir, plan.needs_admin, interactive)?;
    let manifest = app.dir.join("aineo.toml");
    let before = read(&manifest)?;
    let flag = app.dir.join("autostart.json");
    let original = if checked_child(&flag)?.is_some() {
        let mut existing = request(&app, host, None)?;
        let mut task = existing.survey.tasks.remove(0);
        if !host
            .processes()
            .enabled(&crate::manifest::Autostart::Schtask(task.new_name.clone()))?
        {
            return Err(invalid(
                &flag,
                format!("接管任务「{}」不存在或已停用", task.new_name),
            ));
        }
        task.reused = true;
        for (index, t) in survey.tasks.iter_mut().enumerate() {
            t.new_name = format!(r"\aineo\{id}-{}", index + 2);
            t.enabled = None;
        }
        survey.tasks.insert(0, task);
        existing.original
    } else {
        before.clone()
    };
    let mut r = Record {
        version: 1,
        id: id.into(),
        migrated_at: now(&app.dir)?,
        from: plan.from.clone(),
        to: plan.to.clone(),
        old_removed: false,
        original,
        fingerprint: String::new(),
        com: app.manifest.com,
        survey,
    };
    let text = new_manifest(&r)?;
    stopped(home, id, host)?;
    r.fingerprint = host.copy(&r.from, &r.to)?;
    let mut created = false;
    let result = (|| {
        stopped(home, id, host)?;
        if let Some(task) = r.survey.tasks.first()
            && !task.reused
            && let Some(enabled) = task.enabled
        {
            let data = State {
                enabled,
                task: Some(task.clone()),
                original: None,
            };
            write_new(&flag, &encode(&flag, &data)?)?;
            created = true;
        }
        let pending = app.dir.join(".migration.pending");
        write_new(&pending, &encode(&pending, &r)?)?;
        if let Err(e) = replace(&manifest, text.as_bytes()) {
            return Err(rollback(&pending, e, unlink(&pending)));
        }
        let change = transaction(host, &r, Mode::Move, || {
            let path = r.path();
            if checked_child(&path)?.is_some() {
                return Err(invalid(&path, "迁移记录已存在"));
            }
            fs::rename(&pending, &path).map_err(io_error(&path))
        });
        if let Err(e) = change {
            let e = rollback(&pending, e, unlink(&pending));
            return Err(rollback(
                &manifest,
                e,
                replace(&manifest, before.as_bytes()),
            ));
        }
        Ok(())
    })();
    if let Err(e) = result {
        let e = if created {
            rollback(&flag, e, unlink(&flag))
        } else {
            e
        };
        return Err(rollback(&app.dir, e, host.remove(&r.to)));
    }
    Ok(plan)
}

fn delete_original(host: &dyn Host, r: &Record) -> Result<()> {
    check_original(r, host)?;
    if r.old_removed
        || fingerprint(&r.from)? != r.fingerprint
        || fingerprint(&r.to)? != r.fingerprint
    {
        return Err(invalid(
            &r.from,
            "已经删除或迁移后文件发生变化，请核对副本，拒绝删除",
        ));
    }
    host.remove(&r.from)
}
fn remove_with(home: &Home, id: &str, host: &mut dyn Host) -> Result<()> {
    let _lock = lock(&registry::info(home, id)?.dir)?;
    let app = registry::info(home, id)?;
    let mut r = read_record(&app)?;
    stopped(home, id, host)?;
    if r.old_removed {
        return Err(invalid(&r.from, "旧文件夹已经删除"));
    }
    let path = r.path();
    r.old_removed = true;
    let data = encode(&path, &r)?;
    r.old_removed = false;
    let pending = app.dir.join(".removed.json");
    write_new(&pending, &data)?;
    let result = if host.protected(&r.from) {
        host.elevate(&r, Mode::Remove)
    } else {
        delete_original(host, &r)
    };
    if let Err(e) = result {
        return Err(rollback(&path, e, unlink(&pending)));
    }
    fs::rename(&pending, &path).map_err(io_error(&path))
}

fn restore_with(home: &Home, id: &str, host: &mut dyn Host, interactive: bool) -> Result<Record> {
    let _lock = lock(&registry::info(home, id)?.dir)?;
    let app = registry::info(home, id)?;
    if checked_child(&app.dir.join("migration.json"))?.is_none()
        && checked_child(&app.dir.join("autostart.json"))?.is_some()
    {
        require_local(&app.dir, true, interactive)?;
        let r = request(&app, host, None)?;
        host.elevate(&r, Mode::Release)?;
        return Ok(r);
    }
    let r = read_record(&app)?;
    let mut mode = if r.old_removed && host.protected(&r.from) {
        Mode::RestoreCopy
    } else {
        Mode::Restore
    };
    require_local(
        &app.dir,
        r.admin(mode) || mode == Mode::RestoreCopy,
        interactive,
    )?;
    stopped(home, id, host)?;
    let manifest = app.dir.join("aineo.toml");
    let staging = app.dir.join(".restoring");
    if checked_child(&staging)?.is_some() {
        return Err(invalid(&staging, "有上次还原留下的副本，请先核对"));
    }
    check_original(&r, host)?;
    let mut copied = None;
    if r.old_removed {
        if checked_child(&r.from)?.is_some() {
            return Err(invalid(&r.from, "原文件夹已重新出现，不能覆盖"));
        }
        if mode == Mode::Restore {
            match host.copy(&r.to, &r.from) {
                Ok(hash) => copied = Some(hash),
                // 其他受 ACL 限制的父目录也可能不允许创建原目录。只处理创建目标被拒的情况。
                Err(registry::Error::Io { path, source })
                    if path == r.from && source.kind() == std::io::ErrorKind::PermissionDenied =>
                {
                    require_local(&app.dir, true, interactive)?;
                    mode = Mode::RestoreCopy;
                }
                Err(e) => return Err(e),
            }
        }
    } else {
        let current = fingerprint(&r.to)?;
        let old = fingerprint(&r.from)?;
        if current != r.fingerprint && old != current {
            return Err(invalid(
                &r.to,
                "副本已有新数据，原文件夹仍在，请先合并两边的修改再还原",
            ));
        }
    }
    // 提权之前先将原清单完整落盘。只有本次独占创建的临时文件才允许清理。
    let pending = manifest.with_extension("migration.tmp");
    let mut prepared = false;
    let result = write_new(&pending, r.original.as_bytes()).and_then(|()| {
        prepared = true;
        transaction(host, &r, mode, || {
            if read(&pending)? != r.original {
                return Err(invalid(&pending, "待还原清单在操作期间被修改"));
            }
            fs::rename(&r.to, &staging).map_err(io_error(&r.to))?;
            let finish = (|| {
                fs::rename(&pending, &manifest).map_err(io_error(&manifest))?;
                prepared = false;
                if let Err(e) = finish_restore(&r) {
                    return Err(rollback(
                        &manifest,
                        e,
                        replace(&manifest, new_manifest(&r)?.as_bytes()),
                    ));
                }
                Ok(())
            })();
            finish.map_err(|e| {
                rollback(
                    &r.to,
                    e,
                    fs::rename(&staging, &r.to).map_err(io_error(&r.to)),
                )
            })
        })
    });
    if let Err(mut e) = result {
        if prepared {
            e = rollback(&pending, e, unlink(&pending));
        }
        if let Some(hash) = copied {
            e = rollback(&r.from, e, remove_copy(host, &r, &hash));
        }
        return Err(e);
    }
    host.remove(&staging)
        .map_err(|e| invalid(&staging, format!("已还原，清理副本失败：{e}")))?;
    Ok(r)
}

fn teardown_with(
    home: &Home,
    restore: bool,
    host: &mut dyn Host,
    icons: &dyn crate::tray::Host,
) -> Result<Option<PathBuf>> {
    crate::tray::restore_all(home, icons)?;
    // 偏好与软件目录必须保留，程序由用户退出后移除。
    if !restore {
        return Ok(None);
    }
    let desktop = host.desktop()?;
    let path = desktop.join("aineo 还原说明.md");
    let mut text = if checked_child(&path)?.is_some() {
        format!("{}\n\n---\n\n", read(&path)?)
    } else {
        String::new()
    };
    text.push_str(&format!(
        "# aineo 还原说明\n\n执行时间（Unix 秒） {}\n",
        now(&path)?
    ));
    let scan = registry::scan(home);
    let mut errors: Vec<_> = scan
        .errors
        .into_iter()
        .map(|e| format!("{}：{}", e.folder, e.reason))
        .collect();
    for app in scan.apps {
        let id = &app.manifest.id;
        if app.manifest.migrated_from.is_none() {
            let record = checked_child(&app.dir.join("migration.json")).and_then(|migration| {
                if migration.is_some() {
                    Ok(migration)
                } else {
                    checked_child(&app.dir.join("autostart.json"))
                }
            });
            match record {
                Ok(None) => continue,
                Err(e) => {
                    errors.push(format!("{id}：{e}"));
                    continue;
                }
                Ok(Some(_)) => {}
            }
        }
        text.push_str(&format!("\n## {}（{id}）\n\n", app.manifest.name));
        match restore_with(home, id, host, true) {
            Ok(r) => {
                text.push_str(&format!("- 放回位置 \x60{}\x60\n", r.from.display()));
                for s in r.survey.shortcuts {
                    text.push_str(&format!("- 快捷方式 \x60{}\x60\n", s.path.display()))
                }
                for t in r.survey.tasks {
                    text.push_str(&format!("- 计划任务 \x60{}\x60\n", t.old_name))
                }
                for k in r.survey.run_keys {
                    text.push_str(&format!("- Run 键 \x60{}\x60\n", k.name))
                }
                for c in r.com {
                    text.push_str(&format!("- 重新登记 \x60{}\x60\n", c.dll.display()))
                }
            }
            Err(e) => errors.push(format!("{id}：{e}")),
        }
    }
    if errors.is_empty() {
        text.push_str("\n请先备份其他软件及配置，退出后可手动删除 aineo 目录。\n")
    } else {
        text.push_str(&format!(
            "\n## 未完成，请保留 aineo 目录\n\n{}\n",
            errors.join("\n\n")
        ))
    }
    replace(&path, text.as_bytes())?;
    if !errors.is_empty() {
        return Err(invalid(&path, errors.join("；")));
    }
    Ok(Some(path))
}
