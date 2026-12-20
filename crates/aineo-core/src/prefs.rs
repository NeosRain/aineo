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

pub const DEFAULT_CATALOG_URL: &str =
    "https://raw.githubusercontent.com/NeosRain/aineo-catalog/main/";

#[derive(Debug, serde::Serialize)]
pub struct Prefs {
    pub auto_update_check: bool,
    pub catalog_url: String,
    pub close_to_tray: bool,
    pub start_with_windows: bool,
    pub backup_keep: usize,
    pub theme: String,
    pub categories: Vec<String>,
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
pub fn set_tray(
    home: &Home,
    host: &dyn crate::toggle::Host,
    exe: &Path,
    close: bool,
    start: bool,
) -> Result<Prefs> {
    let old = load(home)?;
    fs::create_dir_all(&home.root).map_err(io_error(&home.root))?;
    let (path, mut doc) = document(home)?;
    let original = doc.to_string();
    for (key, on) in [("close_to_tray", close), ("start_with_windows", start)] {
        let mut value = toml_edit::Value::from(on);
        if let Some(old) = doc.get(key).and_then(|item| item.as_value()) {
            *value.decor_mut() = old.decor().clone();
        }
        doc[key] = toml_edit::value(value);
    }
    atomic_write(&path, &doc.to_string())?;
    if old.start_with_windows != start {
        let source = crate::manifest::Autostart::RunKey("aineo".into());
        let cmd = format!(r#""{}" --tray"#, exe.display());
        if let Err(e) = host.enable(&source, start, &cmd) {
            atomic_write(&path, &original).map_err(|rollback| {
                invalid(
                    &path,
                    format!("更新 aineo 自启失败：{e}；恢复偏好失败：{rollback}"),
                )
            })?;
            return Err(invalid(&path, format!("更新 aineo 自启失败：{e}")));
        }
    }
    load(home)
}
fn defaults() -> Vec<String> {
    ["AI", "硬件", "系统工具", "媒体", "开发", "其他"]
        .map(String::from)
        .into()
}
fn validate(path: &Path, names: &[String]) -> Result<()> {
    for (i, n) in names.iter().enumerate() {
        if n.trim().is_empty() || names[..i].contains(n) {
            return Err(invalid(path, format!("分类「{n}」为空或重复")));
        }
    }
    Ok(())
}
pub fn load(home: &Home) -> Result<Prefs> {
    if !home.root.try_exists().map_err(io_error(&home.root))? {
        return Ok(Prefs {
            auto_update_check: true,
            catalog_url: DEFAULT_CATALOG_URL.into(),
            close_to_tray: true,
            start_with_windows: false,
            backup_keep: 10,
            theme: "system".into(),
            categories: defaults(),
        });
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
    let categories = match doc.get("categories") {
        None => defaults(),
        Some(v) => v
            .as_array()
            .and_then(|a| a.iter().map(|v| v.as_str().map(String::from)).collect())
            .ok_or_else(|| invalid(&path, "分类名单必须是字符串数组"))?,
    };
    validate(&path, &categories)?;
    let theme = match doc.get("theme") {
        None => "system",
        Some(value) => validate_theme(&path, value.as_str())?,
    };
    let flag = |key: &str, default| match doc.get(key) {
        None => Ok(default),
        Some(value) => value
            .as_bool()
            .ok_or_else(|| invalid(&path, format!("偏好「{key}」必须为布尔值"))),
    };
    let url = match doc.get("catalog_url") {
        None => DEFAULT_CATALOG_URL,
        Some(value) => validate_catalog_url(&path, value.as_str().unwrap_or_default())?,
    };
    Ok(Prefs {
        auto_update_check: flag("auto_update_check", true)?,
        catalog_url: url.into(),
        close_to_tray: flag("close_to_tray", true)?,
        start_with_windows: flag("start_with_windows", false)?,
        theme: theme.into(),
        backup_keep,
        categories,
    })
}
fn validate_theme<'a>(path: &Path, value: Option<&'a str>) -> Result<&'a str> {
    match value {
        Some(theme @ ("system" | "light" | "dark")) => Ok(theme),
        _ => Err(invalid(path, "主题必须为 system、light 或 dark")),
    }
}

fn validate_catalog_url<'a>(path: &Path, url: &'a str) -> Result<&'a str> {
    if !url.starts_with("https://")
        || url.contains(['?', '#', '\\'])
        || !url.parse::<ureq::http::Uri>().is_ok_and(|uri| {
            uri.host().is_some_and(|h| !h.is_empty())
                && uri.authority().is_some_and(|a| !a.as_str().contains('@'))
        })
    {
        return Err(invalid(
            path,
            "软件目录地址必须使用 https://，不能包含凭据、查询参数或片段",
        ));
    }
    Ok(url)
}

pub fn set_catalog_url(home: &Home, url: &str) -> Result<Prefs> {
    validate_catalog_url(&home.root.join("settings.toml"), url)?;
    set_value(home, "catalog_url", url.into())
}

pub fn set_theme(home: &Home, theme: &str) -> Result<Prefs> {
    validate_theme(&home.root.join("settings.toml"), Some(theme))?;
    set_value(home, "theme", theme.into())
}

pub fn set_auto_update_check(home: &Home, enabled: bool) -> Result<Prefs> {
    set_value(home, "auto_update_check", enabled.into())
}

fn set_value(home: &Home, key: &str, mut value: toml_edit::Value) -> Result<Prefs> {
    fs::create_dir_all(&home.root).map_err(io_error(&home.root))?;
    let (path, mut doc) = document(home)?;
    if let Some(old) = doc.get(key).and_then(|item| item.as_value()) {
        *value.decor_mut() = old.decor().clone();
    }
    doc[key] = toml_edit::value(value);
    atomic_write(&path, &doc.to_string())?;
    load(home)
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
    load(home)
}

fn save(home: &Home, names: Vec<String>) -> Result<Prefs> {
    fs::create_dir_all(&home.root).map_err(io_error(&home.root))?;
    let (path, mut doc) = document(home)?;
    validate(&path, &names)?;
    doc["categories"] = toml_edit::value(names.into_iter().collect::<toml_edit::Array>());
    atomic_write(&path, &doc.to_string())?;
    load(home)
}
pub fn add_category(home: &Home, name: &str) -> Result<Prefs> {
    let mut names = load(home)?.categories;
    names.push(name.into());
    save(home, names)
}
fn index(home: &Home, names: &[String], name: &str) -> Result<usize> {
    names.iter().position(|n| n == name).ok_or_else(|| {
        invalid(
            &home.root.join("settings.toml"),
            format!("分类「{name}」不存在"),
        )
    })
}
pub fn move_category(home: &Home, name: &str, to: usize) -> Result<Prefs> {
    let mut names = load(home)?.categories;
    let from = index(home, &names, name)?;
    if to >= names.len() {
        return Err(invalid(&home.root.join("settings.toml"), "分类位置越界"));
    }
    let item = names.remove(from);
    names.insert(to, item);
    save(home, names)
}
pub fn rename_category(home: &Home, name: &str, new: &str) -> Result<Prefs> {
    change_category(home, name, Some(new))
}
pub fn remove_category(home: &Home, name: &str) -> Result<Prefs> {
    change_category(home, name, None)
}
fn change_category(home: &Home, name: &str, new: Option<&str>) -> Result<Prefs> {
    use crate::registry;
    let mut names = load(home)?.categories;
    let i = index(home, &names, name)?;
    if let Some(new) = new {
        names[i] = new.into();
    } else {
        names.remove(i);
    }
    let prefs = save(home, names)?;
    let scan = registry::scan(home);
    let mut failures: Vec<_> = scan
        .errors
        .into_iter()
        .map(|e| format!("{}：{}", e.folder, e.reason))
        .collect();
    for app in scan.apps {
        let m = app.manifest;
        if m.category.as_deref() == Some(name)
            && let Err(e) = registry::set_category(home, &m.id, new.map(String::from))
        {
            failures.push(format!("{}：{e}", m.id));
        }
    }
    if !failures.is_empty() {
        return Err(invalid(
            &home.apps_dir(),
            format!("名单已保存，部分软件未同步：{}", failures.join("；")),
        ));
    }
    Ok(prefs)
}

pub(crate) fn atomic_write(path: &Path, text: &str) -> Result<()> {
    atomic_write_bytes(path, text.as_bytes())
}

pub(crate) fn atomic_write_bytes(path: &Path, bytes: &[u8]) -> Result<()> {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let temp = path.with_file_name(format!(
        ".aineo-{}-{}.tmp",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let mut f = fs::File::create_new(&temp).map_err(io_error(&temp))?;
    let result = f.write_all(bytes).and_then(|_| f.sync_all());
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
    fn 自动检查更新偏好() {
        // 场景：旧偏好默认开启自动检查，关闭和重新开启均持久化，保留注释。
        let tmp = tempfile::tempdir().unwrap();
        let home = Home::new(tmp.path());
        let file = tmp.path().join("settings.toml");
        fs::write(&file, "theme='dark' # 外观\n").unwrap();
        assert!(load(&home).unwrap().auto_update_check);
        set_auto_update_check(&home, false).unwrap();
        assert!(!load(&home).unwrap().auto_update_check);
        set_auto_update_check(&home, true).unwrap();
        assert!(load(&home).unwrap().auto_update_check);
        assert!(fs::read_to_string(file).unwrap().contains("# 外观"));
    }

    #[test]
    fn 目录地址必须https() {
        // 场景：默认使用官方目录，拒绝非 HTTPS 偏好，手动写入无效地址也报错
        let tmp = tempfile::tempdir().unwrap();
        let home = Home::new(tmp.path());
        assert_eq!(
            load(&home).unwrap().catalog_url,
            "https://raw.githubusercontent.com/NeosRain/aineo-catalog/main/"
        );
        set_catalog_url(&home, "https://example.org/apps/").unwrap();
        for bad in [
            "http://example.org/",
            "https://",
            "https://user@example.org/",
        ] {
            assert!(set_catalog_url(&home, bad).is_err());
        }
        assert_eq!(
            load(&home).unwrap().catalog_url,
            "https://example.org/apps/"
        );
        fs::write(
            tmp.path().join("settings.toml"),
            "catalog_url='http://example.org'",
        )
        .unwrap();
        assert!(load(&home).is_err());
    }

    #[test]
    fn 托盘偏好() {
        // 场景：默认关闭窗口到托盘且不开机启动，修改后持久化并同步 Run 项
        let tmp = tempfile::tempdir().unwrap();
        let h = Home::new(tmp.path());
        let host = crate::toggle::tests::Fake::new(false, false);
        let exe = Path::new(r"C:\A B\aineo.exe");
        let p = load(&h).unwrap();
        assert!(p.close_to_tray && !p.start_with_windows);
        set_tray(&h, &host, exe, false, true).unwrap();
        let p = load(&h).unwrap();
        assert!(!p.close_to_tray && p.start_with_windows);
        assert_eq!(
            *host.run.borrow(),
            Some(("aineo".into(), r#""C:\A B\aineo.exe" --tray"#.into()))
        );
        set_tray(&h, &host, exe, true, false).unwrap();
        assert!(host.run.borrow().is_none());
        assert!(!load(&h).unwrap().start_with_windows);
    }
    #[test]
    fn 自启写入被拒时保留原偏好() {
        // 场景：Run 项写入失败，原有主题、注释和托盘偏好保持不变
        let tmp = tempfile::tempdir().unwrap();
        let h = Home::new(tmp.path());
        let path = tmp.path().join("settings.toml");
        let original = "theme='dark' # 外观\nclose_to_tray=true\n";
        fs::write(&path, original).unwrap();
        let host = crate::toggle::tests::Fake::new(false, true);
        assert!(set_tray(&h, &host, Path::new("aineo.exe"), false, true).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), original);
        assert!(host.run.borrow().is_none());
    }
    #[test]
    fn 主题偏好默认跟随系统并可保存() {
        // 场景：缺少主题时跟随系统，保存主题后重读，保留其他字段和注释（issue #006）
        let tmp = tempfile::tempdir().unwrap();
        let home = Home::new(tmp.path());
        let file = tmp.path().join("settings.toml");
        assert_eq!(load(&home).unwrap().theme, "system");
        fs::write(&file, "# 偏好\nbackup_keep = 3\n").unwrap();
        assert_eq!(load(&home).unwrap().theme, "system");
        set_theme(&home, "dark").unwrap();
        assert_eq!(load(&home).unwrap().theme, "dark");
        assert!(
            fs::read_to_string(&file)
                .unwrap()
                .contains("# 偏好\nbackup_keep = 3")
        );
        fs::write(&file, "theme = \"dark\" # 外观\n").unwrap();
        assert_eq!(set_theme(&home, "light").unwrap().theme, "light");
        assert!(fs::read_to_string(&file).unwrap().contains("# 外观"));
        assert_eq!(set_theme(&home, "system").unwrap().theme, "system");
    }
    #[test]
    fn 非法主题被拒绝() {
        // 场景：设置非法主题时报错且不改文件，直接写入非法主题也不能读取（issue #006）
        let tmp = tempfile::tempdir().unwrap();
        let home = Home::new(tmp.path());
        let file = tmp.path().join("settings.toml");
        fs::write(&file, "theme = 'dark'\n").unwrap();
        assert!(set_theme(&home, "blue").is_err());
        assert_eq!(fs::read_to_string(&file).unwrap(), "theme = 'dark'\n");
        fs::write(&file, "theme = 'blue'\n").unwrap();
        assert!(load(&home).is_err());
    }
    #[test]
    fn 移动分类保留其他偏好() {
        // 场景：新增分类后移到首位，拒绝重复名称，保留备份份数
        let tmp = tempfile::tempdir().unwrap();
        let h = Home::new(tmp.path());
        set_backup_keep(&h, 3).unwrap();
        add_category(&h, "绘图").unwrap();
        assert!(add_category(&h, "绘图").is_err());
        move_category(&h, "绘图", 0).unwrap();
        let p = load(&h).unwrap();
        assert_eq!(p.backup_keep, 3);
        assert_eq!(
            p.categories,
            ["绘图", "AI", "硬件", "系统工具", "媒体", "开发", "其他"]
        );
    }
    #[test]
    fn 默认分类名单() {
        // 场景：没有偏好文件时按顺序提供六个主分类
        let tmp = tempfile::tempdir().unwrap();
        assert_eq!(
            load(&Home::new(tmp.path())).unwrap().categories,
            ["AI", "硬件", "系统工具", "媒体", "开发", "其他"]
        );
    }
    #[test]
    fn 分类改名删除同步到软件() {
        // 场景：主分类改名再删除，软件先改名后清空
        use crate::registry;
        let (_tmp, h, _) = crate::fixtures::app("");
        registry::set_category(&h, "demo", Some("开发".into())).unwrap();
        rename_category(&h, "开发", "编程").unwrap();
        assert_eq!(
            registry::info(&h, "demo")
                .unwrap()
                .manifest
                .category
                .as_deref(),
            Some("编程")
        );
        remove_category(&h, "编程").unwrap();
        assert_eq!(registry::info(&h, "demo").unwrap().manifest.category, None);
    }
    #[test]
    fn 没有偏好文件时默认保留10份() {
        // 场景：新根目录没有偏好文件，默认保留十份
        let tmp = tempfile::tempdir().unwrap();
        assert_eq!(load(&Home::new(tmp.path())).unwrap().backup_keep, 10);
    }
}
