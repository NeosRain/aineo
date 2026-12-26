use crate::{
    home::Home,
    id::{is_valid_id, registration_id},
    manifest::{Manifest, Run, Source},
};
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

/// 调用方校验软件文件夹时，使用与 App.dir 一致的规范路径形式。
pub use dunce::canonicalize;

#[derive(Debug)]
pub struct App {
    pub dir: PathBuf,
    pub manifest: Manifest,
}

#[derive(Debug, Default)]
pub struct Scan {
    pub apps: Vec<App>,
    pub errors: Vec<ScanError>,
}

#[derive(Debug, serde::Serialize)]
pub struct ScanError {
    pub folder: String,
    pub reason: String,
}

#[derive(Default, Debug)]
pub struct RegisterOptions {
    pub id: Option<String>,
    pub entry: Option<String>,
    pub copy: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(
        "这个开机自启是最高权限计划任务，需要管理员才能修改。点「接管自启」授权一次，以后开关不再弹窗。"
    )]
    NeedsTakeover,
    #[error("无法操作「{path}」：{source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("「{path}」：{reason}")]
    Invalid { path: PathBuf, reason: String },
    #[error("没有这个软件：{0}")]
    Missing(String),
}

pub(crate) type Result<T> = std::result::Result<T, Error>;

pub(crate) fn io_error(path: &Path) -> impl FnOnce(io::Error) -> Error + '_ {
    |source| Error::Io {
        path: path.to_owned(),
        source,
    }
}

pub(crate) fn invalid(path: &Path, reason: impl Into<String>) -> Error {
    Error::Invalid {
        path: path.to_owned(),
        reason: reason.into(),
    }
}

fn optional<T>(path: &Path, result: io::Result<T>) -> Result<Option<T>> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(io_error(path)(e)),
    }
}

// 从已规范化的父目录逐层检查，禁止经符号链接、目录联接或别名跳转。
pub(crate) fn checked_child(path: &Path) -> Result<Option<fs::Metadata>> {
    let Some(meta) = optional(path, path.symlink_metadata())? else {
        return Ok(None);
    };
    if meta.is_symlink() || dunce::canonicalize(path).map_err(io_error(path))? != path {
        return Err(invalid(path, "路径越界或存在链接"));
    }
    Ok(Some(meta))
}

pub(crate) fn apps_dir(home: &Home) -> Result<Option<PathBuf>> {
    let Some(root) = optional(&home.root, dunce::canonicalize(&home.root))? else {
        return Ok(None);
    };
    let apps = root.join("apps");
    Ok(checked_child(&apps)?.map(|_| apps))
}

fn read_app(dir: &Path) -> Result<Option<App>> {
    let Some(meta) = checked_child(dir)? else {
        return Ok(None);
    };
    if !meta.is_dir() {
        return Ok(None);
    }
    let path = dir.join("aineo.toml");
    let Some(meta) = checked_child(&path)? else {
        return Ok(None);
    };
    if !meta.is_file() {
        return Err(invalid(&path, "清单必须是普通文件"));
    }
    let text = fs::read_to_string(&path).map_err(io_error(&path))?;
    let folder = dir.file_name().unwrap_or_default().to_string_lossy();
    let manifest = Manifest::parse(&text, &folder).map_err(|reason| invalid(&path, reason))?;
    Ok(Some(App {
        dir: dir.to_owned(),
        manifest,
    }))
}

pub fn info(home: &Home, id: &str) -> Result<App> {
    if !is_valid_id(id) {
        return Err(invalid(&home.apps_dir(), format!("软件 ID「{id}」不合法")));
    }
    let missing = || Error::Missing(id.to_owned());
    let apps = apps_dir(home)?.ok_or_else(missing)?;
    read_app(&apps.join(id))?.ok_or_else(missing)
}

fn edit_field(home: &Home, id: &str, key: &str, value: Option<toml_edit::Value>) -> Result<()> {
    let path = info(home, id)?.dir.join("aineo.toml");
    let mut text = fs::read_to_string(&path).map_err(io_error(&path))?;
    // 只替换 toml_edit 定位的字节区间，保留独立注释、混合换行和末尾空白。
    let doc = toml_edit::Document::parse(text.as_str())
        .map_err(|e| invalid(&path, format!("清单格式错误：{}", e.message())))?;
    if let Some(item) = doc.get(key) {
        let missing = || invalid(&path, format!("无法定位清单字段「{key}」"));
        let span = item.span().ok_or_else(missing)?;
        if let Some(value) = value {
            text.replace_range(span, &value.to_string());
        } else {
            let start = doc
                .as_table()
                .key(key)
                .and_then(|k| k.span())
                .ok_or_else(missing)?
                .start;
            let suffix = &text[span.end..];
            let end = span.end
                + if suffix.starts_with("\r\n") {
                    2
                } else {
                    usize::from(suffix.starts_with('\n'))
                };
            text.replace_range(start..end, "");
        }
    } else if let Some(value) = value {
        let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
        let start = if text.starts_with('\u{feff}') { 3 } else { 0 };
        text.insert_str(start, &format!("{key} = {value}{newline}"));
    } else {
        return Ok(());
    }
    crate::prefs::atomic_write(&path, &text)
}

pub fn set_category(home: &Home, id: &str, category: Option<String>) -> Result<()> {
    if let Some(name) = &category
        && !crate::prefs::load(home)?.categories.contains(name)
    {
        return Err(invalid(
            &home.root.join("settings.toml"),
            format!("软件「{id}」的分类「{name}」不在名单里"),
        ));
    }
    edit_field(home, id, "category", category.map(Into::into))
}

pub fn set_tags(home: &Home, id: &str, tags: Vec<String>) -> Result<()> {
    edit_field(
        home,
        id,
        "tags",
        Some(tags.into_iter().collect::<toml_edit::Array>().into()),
    )
}

impl Scan {
    fn error(&mut self, folder: String, error: Error) {
        self.errors.push(ScanError {
            folder,
            reason: error.to_string(),
        });
    }
}

pub fn scan(home: &Home) -> Scan {
    let mut result = Scan::default();
    if let Err(error) = scan_into(home, &mut result) {
        result.error("apps".into(), error);
    }
    result
        .apps
        .sort_by(|a, b| a.manifest.id.cmp(&b.manifest.id));
    result.errors.sort_by(|a, b| a.folder.cmp(&b.folder));
    result
}

fn scan_into(home: &Home, result: &mut Scan) -> Result<()> {
    let Some(apps) = apps_dir(home)? else {
        return Ok(());
    };
    for entry in fs::read_dir(&apps).map_err(io_error(&apps))? {
        match entry {
            Ok(entry)
                if entry
                    .file_name()
                    .to_str()
                    .and_then(|s| s.strip_prefix(".staging-"))
                    .is_some_and(is_valid_id) =>
            {
                continue;
            }
            Ok(entry) => match read_app(&entry.path()) {
                Ok(Some(app)) => result.apps.push(app),
                Ok(None) => {}
                Err(e) => result.error(entry.file_name().to_string_lossy().into_owned(), e),
            },
            Err(e) => result.error("apps".into(), io_error(&apps)(e)),
        }
    }
    Ok(())
}

fn detect_program(src: &Path) -> Result<String> {
    let mut program = None;
    for entry in fs::read_dir(src).map_err(io_error(src))? {
        let entry = entry.map_err(io_error(src))?;
        let path = entry.path();
        if path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
            && entry.file_type().map_err(io_error(&path))?.is_file()
        {
            if program.is_some() {
                return Err(invalid(src, "顶层有多个 exe，请用 --entry 指定入口"));
            }
            program =
                Some(entry.file_name().into_string().map_err(|_| {
                    invalid(&path, "程序名不是有效的 Unicode，请用 --entry 指定入口")
                })?);
        }
    }
    program.ok_or_else(|| invalid(src, "顶层没有 exe，请用 --entry 指定入口"))
}

pub(crate) fn resolve_entry(src: &Path, entry: Option<&str>) -> Result<(String, Vec<String>)> {
    let Some(command) = entry else {
        return Ok((detect_program(src)?, Vec::new()));
    };
    let command = command.trim();
    // 兼容旧入口 python 'my script.py'。双引号命令和路径内部的撇号原样交给 winsplit。
    let mut input = command.to_owned();
    if !command.contains('"') {
        for (pos, _) in command.match_indices('\'') {
            if pos == 0
                || command[..pos].ends_with(char::is_whitespace)
                || pos + 1 == command.len()
                || command[pos + 1..].starts_with(char::is_whitespace)
            {
                input.replace_range(pos..pos + 1, "\"");
            }
        }
    }
    // winsplit 会跳过空参数，并接受未闭合的引号。额外的末尾参数应当独立成词。
    if input
        .strip_prefix("\"\"")
        .is_some_and(|s| s.starts_with(char::is_whitespace))
    {
        return Err(invalid(src, "--entry 必须包含程序名"));
    }
    input.push_str(" .");
    let mut words = winsplit::split(&input);
    if words.pop().as_deref() != Some(".") {
        return Err(invalid(src, "无法解析 --entry，请检查引号"));
    }
    let mut words = words.into_iter();
    let program = words
        .next()
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| invalid(src, "--entry 必须包含程序名"))?;
    Ok((program, words.collect()))
}

// 超长路径可能保留扩展前缀，而较短的来源目录已去掉前缀。
fn within_source(path: &Path, src: &Path) -> bool {
    path.ancestors()
        .any(|ancestor| dunce::simplified(ancestor) == src)
}

fn prepare_apps(home: &Home, src: &Path) -> Result<PathBuf> {
    // 建目录前检查最近的已存在祖先，避免写入原文件夹或递归复制。
    let root = std::path::absolute(&home.root).map_err(io_error(&home.root))?;
    for ancestor in root.ancestors() {
        if let Some(existing) = optional(ancestor, dunce::canonicalize(ancestor))? {
            if within_source(&existing, src) {
                return Err(invalid(
                    &root,
                    format!("根目录不能位于原文件夹「{}」内", src.display()),
                ));
            }
            break;
        }
    }
    ensure_apps(&root, Some(src))
}

pub(crate) fn ensure_apps(root: &Path, src: Option<&Path>) -> Result<PathBuf> {
    fs::create_dir_all(root).map_err(io_error(root))?;
    let apps = dunce::canonicalize(root)
        .map_err(io_error(root))?
        .join("apps");
    if let Some(src) = src
        && within_source(&apps, src)
    {
        return Err(invalid(src, "不能在原文件夹内登记软件"));
    }
    if checked_child(&apps)?.is_none() {
        fs::create_dir(&apps).map_err(io_error(&apps))?;
    }
    Ok(apps)
}

fn copy_tree(src: &Path, dest: &Path) -> Result<()> {
    fs::create_dir(dest).map_err(io_error(dest))?;
    copy_contents(src, dest)
}

pub(crate) fn copy_contents(src: &Path, dest: &Path) -> Result<()> {
    for entry in fs::read_dir(src).map_err(io_error(src))? {
        let entry = entry.map_err(io_error(src))?;
        let path = entry.path();
        let target = dest.join(entry.file_name());
        let meta = checked_child(&path)?.ok_or_else(|| invalid(&path, "拷贝时来源已消失"))?;
        if meta.is_dir() {
            copy_tree(&path, &target)?;
        } else if meta.is_file() {
            fs::copy(&path, &target)
                .map_err(|e| invalid(&target, format!("从「{}」拷贝失败：{e}", path.display())))?;
        } else {
            return Err(invalid(&path, "无法拷贝特殊文件"));
        }
    }
    Ok(())
}

fn write_app(dir: &Path, src: &Path, copy: bool, text: &str) -> Result<()> {
    if copy {
        copy_tree(src, &dir.join("app"))?;
    }
    let file = dir.join("aineo.toml");
    fs::File::create_new(&file)
        .and_then(|mut f| f.write_all(text.as_bytes()))
        .map_err(io_error(&file))
}

fn is_build_dir(name: &str) -> bool {
    const NAMES: &[&str] = &[
        "dist", "bin", "build", "out", "output", "release", "debug", "publish", "target", "x64",
        "x86", "win64", "win-x64", "portable", "app",
    ];
    NAMES.iter().any(|dir| name.eq_ignore_ascii_case(dir))
}

const OCCUPIED: &str = "软件 ID 已存在，请用 --id 指定其他 ID";

fn check_registration_id(home: &Home, path: &Path, id: &str) -> Result<()> {
    if !is_valid_id(id) {
        return Err(invalid(
            path,
            format!("软件 ID「{id}」不合法，请用 --id 指定 1–64 位小写字母、数字或连字符"),
        ));
    }

    if let Some(apps) = apps_dir(home)? {
        let dir = apps.join(id);
        if optional(&dir, dir.symlink_metadata())?.is_some() {
            return Err(invalid(&dir, OCCUPIED));
        }
    }
    Ok(())
}

pub fn register(home: &Home, path: &Path, options: RegisterOptions) -> Result<App> {
    let src = dunce::canonicalize(path).map_err(io_error(path))?;
    if !src.metadata().map_err(io_error(&src))?.is_dir() {
        return Err(invalid(path, "请指定软件所在的文件夹"));
    }
    let folder = src
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or_else(|| invalid(path, "无法读取软件文件夹名"))?;
    // 已知 ID 时先检查占用，避免入口错误掩盖冲突。
    if let Some(id) = &options.id {
        check_registration_id(home, path, id)?;
    }
    let build_dir = is_build_dir(folder);
    let detected = if build_dir && options.entry.is_none() {
        Some(detect_program(&src)?)
    } else {
        None
    };
    let name = if let Some(program) = &detected {
        Path::new(program)
            .file_stem()
            .and_then(|s| s.to_str())
            .ok_or_else(|| invalid(path, format!("无法从入口「{program}」读取软件名")))?
    } else if build_dir {
        src.ancestors()
            .skip(1)
            .filter_map(|dir| dir.file_name()?.to_str())
            .find(|name| !is_build_dir(name))
            .or(options.id.as_deref())
            .ok_or_else(|| invalid(path, "找不到可用的上级文件夹名，请用 --id 指定软件 ID"))?
    } else {
        folder
    }
    .to_owned();
    let id = match options.id {
        Some(id) => id,
        None => {
            let id = registration_id(&name);
            check_registration_id(home, path, &id)?;
            id
        }
    };
    let (program, args) = match detected {
        Some(program) => (program, Vec::new()),
        None => resolve_entry(&src, options.entry.as_deref())?,
    };
    let apps = prepare_apps(home, &src)?;
    let dir = apps.join(&id);
    let manifest = Manifest {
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
        id,
        name,
        version: String::new(),
        category: None,
        ui: None,
        homepage: None,
        tags: Vec::new(),
        description: String::new(),
        run: Run {
            program,
            args,
            cwd: if options.copy {
                PathBuf::from("app")
            } else {
                src.clone()
            },
        },
        source: if options.copy {
            Source::Copy
        } else {
            Source::Local { path: src.clone() }
        },
    };
    let file = dir.join("aineo.toml");
    let text = toml::to_string_pretty(&manifest)
        .map_err(|e| invalid(&file, format!("无法生成清单：{e}")))?;
    fs::create_dir(&dir).map_err(|e| match e.kind() {
        io::ErrorKind::AlreadyExists => invalid(&dir, OCCUPIED),
        _ => io_error(&dir)(e),
    })?;
    if let Err(error) = write_app(&dir, &src, options.copy, &text) {
        // 只回收本次独占创建的软件文件夹。
        if let Err(cleanup) = remove_tree(&dir) {
            return Err(invalid(&dir, format!("{error}；清理未完成：{cleanup}")));
        }
        return Err(error);
    }
    Ok(App { dir, manifest })
}

pub(crate) fn remove_tree(dir: &Path) -> Result<()> {
    if checked_child(dir)?.is_some() {
        fs::remove_dir_all(dir).map_err(io_error(dir))?;
    }
    Ok(())
}

// 先完整检查待删内容，避免发现越界链接时清单已经被删。
pub(crate) fn check_tree(path: &Path) -> Result<bool> {
    let meta = checked_child(path)?.ok_or_else(|| invalid(path, "检查时路径已消失"))?;
    if meta.is_dir() {
        for entry in fs::read_dir(path).map_err(io_error(path))? {
            check_tree(&entry.map_err(io_error(path))?.path())?;
        }
    }
    Ok(meta.is_dir())
}

pub fn uninstall(home: &Home, id: &str, purge: bool) -> Result<()> {
    let app = info(home, id)?;
    let _migration = crate::migrate::if_present(&app.dir)?;
    if app.manifest.migrated_from.is_some()
        || checked_child(&app.dir.join("autostart.json"))?.is_some()
    {
        return Err(invalid(
            &app.dir,
            "请先还原迁移，避免删除还原记录或破坏自启",
        ));
    }
    let dir = &app.dir;
    if purge || matches!(app.manifest.source, Source::Local { .. }) {
        check_tree(dir)?;
        return remove_tree(dir);
    }
    let mut targets = Vec::new();
    let mut has_config = false;
    for entry in fs::read_dir(dir).map_err(io_error(dir))? {
        let entry = entry.map_err(io_error(dir))?;
        let name = entry.file_name();
        if name == "config" || (cfg!(windows) && name.eq_ignore_ascii_case("config")) {
            has_config = true;
            continue;
        }
        let path = entry.path();
        let is_dir = check_tree(&path)?;
        targets.push((path, is_dir));
    }
    if !has_config {
        return remove_tree(dir);
    }
    // 清单最后删除，前面的操作若失败仍可重试卸载。
    targets.sort_by_key(|(path, _)| path.ends_with("aineo.toml"));
    for (path, is_dir) in targets {
        if is_dir {
            remove_tree(&path)?;
        } else {
            fs::remove_file(&path).map_err(io_error(&path))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
