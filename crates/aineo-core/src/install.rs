//! 在独占的暂存目录里准备本体，清单最后就位。
mod git;
mod release;

use crate::{
    home::Home,
    id::{is_valid_id, slugify},
    manifest::{Manifest, Run, Source},
    registry::{self, App, Result, checked_child, invalid, io_error},
};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

#[derive(Default, Debug)]
pub struct InstallOptions {
    pub id: Option<String>,
    pub asset: Option<String>,
    pub entry: Option<String>,
    pub no_verify: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub enum UpdateOutcome {
    Updated { from: String, to: String },
    UpToDate,
}

pub(crate) fn repository(spec: &str) -> Option<(&str, &str)> {
    let repo = spec
        .strip_prefix("https://github.com/")
        .or_else(|| spec.strip_prefix("github.com/"))
        .unwrap_or(spec);
    let (owner, name) = repo.split_once('/')?;
    for part in [owner, name] {
        if matches!(part, "" | "." | "..")
            || !part
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
        {
            return None;
        }
    }
    Some((repo, name))
}

struct Stage {
    path: PathBuf,
    cleanup: bool,
}

fn staged<T>(dir: &Path, id: &str, prepare: impl FnOnce(&mut Stage) -> Result<T>) -> Result<T> {
    let path = dir.with_file_name(format!(".staging-{id}"));
    fs::create_dir(&path).map_err(io_error(&path))?;
    let mut stage = Stage {
        path,
        cleanup: true,
    };
    let result = prepare(&mut stage);
    if stage.cleanup
        && let Err(cleanup) = registry::remove_tree(&stage.path)
    {
        let status = match result {
            Ok(_) => "已就位".to_string(),
            Err(e) => e.to_string(),
        };
        return Err(invalid(
            &stage.path,
            format!("{status}；暂存目录清理失败：{cleanup}"),
        ));
    }
    result
}

fn rename(src: &Path, dest: &Path) -> Result<()> {
    fs::rename(src, dest)
        .map_err(|e| invalid(dest, format!("从「{}」改名失败：{e}", src.display())))
}

impl Stage {
    // 旧本体只在清单就位后才随暂存目录删除。回滚失败时留下可恢复的副本。
    fn publish(&mut self, dir: &Path, replace: bool) -> Result<()> {
        let payload = dir.join("app");
        let old = self.path.join("old");
        let new = self.path.join("app");
        if replace {
            rename(&payload, &old)?;
        }
        let mut moved = false;
        let result = rename(&new, &payload).and_then(|()| {
            moved = true;
            rename(&self.path.join("aineo.toml"), &dir.join("aineo.toml"))
        });
        if let Err(error) = result {
            let rollback = || {
                if moved {
                    rename(&payload, &new)?;
                }
                if replace {
                    rename(&old, &payload)?;
                }
                Ok::<_, registry::Error>(())
            };
            if let Err(e) = rollback() {
                self.cleanup = false;
                return Err(invalid(
                    &self.path,
                    format!("{error}；回滚失败，已保留暂存目录：{e}"),
                ));
            }
            return Err(error);
        }
        Ok(())
    }
}

fn has_config_only(dir: &Path) -> Result<bool> {
    let Some(meta) = checked_child(dir)? else {
        return Ok(false);
    };
    if meta.is_dir() {
        let mut files = fs::read_dir(dir).map_err(io_error(dir))?;
        if let Some(file) = files.next().transpose().map_err(io_error(dir))?
            && (file.file_name() == "config"
                || (cfg!(windows) && file.file_name().eq_ignore_ascii_case("config")))
            && files.next().transpose().map_err(io_error(dir))?.is_none()
            && checked_child(&file.path())?.is_some_and(|meta| meta.is_dir())
        {
            return Ok(true);
        }
    }
    Err(invalid(dir, "软件 ID 已存在，请用 --id 指定其他 ID"))
}

fn write_manifest(stage: &Path, manifest: &Manifest) -> Result<()> {
    let file = stage.join("aineo.toml");
    let text = toml::to_string_pretty(manifest)
        .map_err(|e| invalid(&file, format!("无法生成清单：{e}")))?;
    fs::File::create_new(&file)
        .and_then(|mut f| f.write_all(text.as_bytes()))
        .map_err(io_error(&file))
}

#[derive(serde::Deserialize)]
struct Bundled {
    category: Option<String>,
    #[serde(default)]
    tags: Vec<String>,
    name: Option<String>,
    #[serde(default)]
    description: String,
    run: Run,
}

fn bundled(payload: &Path) -> Result<Option<Bundled>> {
    let path = payload.join("aineo.toml");
    if checked_child(&path)?.is_none() {
        return Ok(None);
    }
    let text = fs::read_to_string(&path).map_err(io_error(&path))?;
    let mut bundled: Bundled = toml::from_str(&text)
        .map_err(|e| invalid(&path, format!("自带清单格式错误：{}", e.message())))?;
    let run = &mut bundled.run;
    let relative = |s: &str| {
        !s.starts_with(['/', '\\'])
            && s.split(['/', '\\'])
                .all(|p| matches!(p, "" | ".") || release::safe_segment(p))
    };
    if run.program.trim().is_empty()
        || !relative(&run.program)
        || !relative(&run.cwd.to_string_lossy())
    {
        return Err(invalid(&path, "入口程序和工作目录必须使用本体内的相对路径"));
    }
    run.cwd = Path::new("app").join(&run.cwd);
    Ok(Some(bundled))
}

pub fn install(home: &Home, spec: &str, options: InstallOptions) -> Result<App> {
    install_with_manifest(home, spec, options, None)
}

// 目录接入声明必须在暂存阶段合入，避免发布后再写清单失败。
pub(crate) fn install_with_manifest(
    home: &Home,
    spec: &str,
    options: InstallOptions,
    catalog: Option<Manifest>,
) -> Result<App> {
    let (repo, name) = repository(spec)
        .ok_or_else(|| invalid(&home.apps_dir(), "GitHub 仓库格式应为 owner/name"))?;
    let id = options.id.unwrap_or_else(|| slugify(name));
    if !is_valid_id(&id) {
        return Err(invalid(
            &home.apps_dir(),
            format!("软件 ID「{id}」不合法，请用 --id 指定"),
        ));
    }
    let dir = registry::ensure_apps(&home.root, None)?.join(&id);
    let reconnect = has_config_only(&dir)?;
    staged(&dir, &id, |transaction| {
        let stage = &transaction.path;
        let payload = stage.join("app");
        let (version, source) = match release::latest(repo, stage)? {
            Some(latest) => (
                latest.tag_name.clone(),
                latest.prepare(repo, stage, options.asset.as_deref(), options.no_verify)?,
            ),
            None if catalog.is_some() => {
                return Err(invalid(stage, format!("{repo} 没有可校验的 Release")));
            }
            None => git::clone(stage, repo)?,
        };
        let entry = match bundled(&payload)? {
            Some(entry) => entry,
            None => {
                let (program, args) = registry::resolve_entry(&payload, options.entry.as_deref())?;
                Bundled {
                    category: None,
                    tags: vec![],
                    name: None,
                    description: String::new(),
                    run: Run {
                        program,
                        args,
                        cwd: PathBuf::from("app"),
                    },
                }
            }
        };
        let mut manifest = Manifest {
            catalog: None,
            tray: false,
            api: None,
            migrate: None,
            migrated_from: None,
            com: vec![],
            config: vec![],
            setting: vec![],
            toggle: vec![],
            action: vec![],
            hotkey: vec![],
            id: id.clone(),
            name: entry.name.unwrap_or_else(|| name.to_owned()),
            version,
            category: entry.category,
            ui: None,
            homepage: Some(format!("https://github.com/{repo}")),
            tags: entry.tags,
            description: entry.description,
            run: entry.run,
            source,
        };
        if let Some(m) = catalog {
            manifest.catalog = Some(id.clone());
            manifest.config = m.config;
            manifest.setting = m.setting;
            manifest.toggle = m.toggle;
            manifest.action = m.action;
            manifest.hotkey = m.hotkey;
            manifest.api = m.api;
            manifest.ui = m.ui;
            manifest.tray = m.tray;
            manifest.category = m.category.or(manifest.category);
            manifest.homepage = m.homepage.or(manifest.homepage);
            if !m.tags.is_empty() {
                manifest.tags = m.tags;
            }
            if !m.description.is_empty() {
                manifest.description = m.description;
            }
            manifest = manifest.checked(&id).map_err(|e| invalid(&dir, e))?;
        }
        write_manifest(stage, &manifest)?;
        if has_config_only(&dir)? != reconnect {
            return Err(invalid(&dir, "安装期间软件文件夹发生变化"));
        }
        if reconnect {
            transaction.publish(&dir, false)?;
        } else {
            rename(stage, &dir)?;
            transaction.cleanup = false;
        }
        Ok(App {
            dir: dir.clone(),
            manifest,
        })
    })
}

// 发现页与实际更新都只比较 GitHub 返回的标签，不假设版本号格式。
fn newer_release<'a>(
    repo: &'a str,
    tag: &str,
    dir: &Path,
) -> Result<Option<(&'a str, release::Release)>> {
    let (repo, _) = repository(repo).ok_or_else(|| invalid(dir, "清单中的 GitHub 仓库名不合法"))?;
    let latest = release::latest(repo, dir)?
        .ok_or_else(|| invalid(dir, format!("{repo} 没有可更新的 Release")))?;
    Ok((latest.tag_name != tag).then_some((repo, latest)))
}

pub(crate) fn has_update(app: &App) -> Result<bool> {
    Ok(update_tag(app)?.is_some())
}

pub(crate) fn update_tag(app: &App) -> Result<Option<String>> {
    let Source::GithubRelease { repo, tag, .. } = &app.manifest.source else {
        return Ok(None);
    };
    Ok(newer_release(repo, tag, &app.dir)?.map(|(_, latest)| latest.tag_name))
}

pub(crate) fn latest_tag(repo: &str, dir: &Path) -> Result<String> {
    release::latest(repo, dir)?
        .map(|latest| latest.tag_name)
        .ok_or_else(|| invalid(dir, format!("{repo} 没有可更新的 Release")))
}

pub fn update(home: &Home, id: &str) -> Result<UpdateOutcome> {
    let App { dir, mut manifest } = registry::info(home, id)?;
    match manifest.source {
        Source::Local { .. } => return Err(invalid(&dir, "原地登记的软件不由 aineo 更新")),
        Source::Copy => return Err(invalid(&dir, "拷贝登记的软件不由 aineo 更新")),
        _ => {}
    }
    staged(&dir, id, |stage| {
        let payload = dir.join("app");
        let from = manifest.version.clone();
        match &manifest.source {
            Source::GithubRelease { repo, tag, .. } => {
                let Some((repo, latest)) = newer_release(repo, tag, &dir)? else {
                    return Ok(UpdateOutcome::UpToDate);
                };
                manifest.version = latest.tag_name.clone();
                manifest.source = latest.prepare(repo, &stage.path, None, false)?;
                let new = stage.path.join("app");
                registry::check_tree(&payload)?;
                if let Some(entry) = bundled(&new)? {
                    if let Some(name) = entry.name {
                        manifest.name = name;
                    }
                    manifest.description = entry.description;
                    manifest.run = entry.run;
                } else if manifest.run.cwd == Path::new("app")
                    && manifest.run.args.is_empty()
                    && manifest.run.program.to_ascii_lowercase().ends_with(".exe")
                    && release::safe_segment(&manifest.run.program)
                    && checked_child(&payload.join(&manifest.run.program))?.is_some()
                    && checked_child(&new.join(&manifest.run.program))?.is_none()
                {
                    // 旧版顶层 exe 改名，重新推断入口。其余手动命令按原样保留。
                    manifest.run.program = registry::resolve_entry(&new, None)?.0;
                }
                write_manifest(&stage.path, &manifest)?;
                stage.publish(&dir, true)?;
            }
            Source::Git { url, .. } => {
                let (version, source) = git::pull(&payload, url)?;
                if source == manifest.source {
                    return Ok(UpdateOutcome::UpToDate);
                }
                manifest.version = version;
                manifest.source = source;
                write_manifest(&stage.path, &manifest)?;
                rename(&stage.path.join("aineo.toml"), &dir.join("aineo.toml"))?;
            }
            _ => unreachable!(),
        }
        Ok(UpdateOutcome::Updated {
            from,
            to: manifest.version,
        })
    })
}
