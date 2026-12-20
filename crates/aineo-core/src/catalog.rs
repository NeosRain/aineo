//! 软件目录。清单与推荐方案分别按索引校验，安装前另行核对上游资产摘要。
use crate::{
    home::Home,
    install::repository,
    manifest::{Manifest, Source},
    prefs,
    registry::{self, Result, checked_child, invalid, io_error},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{fs, path::Path};

#[derive(Debug, Serialize, Deserialize)]
pub struct Index {
    pub version: u32,
    pub apps: Vec<Entry>,
    #[serde(skip)]
    pub stale: bool,
}

#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub description: String,
    pub category: Option<String>,
    pub tags: Vec<String>,
    pub homepage: Option<String>,
    pub repo: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub asset: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub entry: Option<String>,
    pub manifest: String,
    pub manifest_sha256: String,
    #[serde(default)]
    pub profiles: Vec<ProfileRef>,
}
#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct ProfileRef {
    pub file: String,
    pub name: String,
    pub description: String,
    pub sha256: String,
}

fn valid_file(id: &str, file: &str) -> bool {
    file.strip_prefix(&format!("apps/{id}/profiles/"))
        .and_then(|f| f.strip_suffix(".toml"))
        .is_some_and(|stem| {
            !stem.is_empty()
                && !stem.contains(['/', '\\', ':', '%', '?', '#'])
                && !stem.chars().any(char::is_control)
        })
}

fn parse_profile(bytes: &[u8], id: &str, path: &Path) -> Result<crate::profile::Profile> {
    let text =
        std::str::from_utf8(bytes).map_err(|e| invalid(path, format!("方案编码错误：{e}")))?;
    let p = crate::profile::parse(text).map_err(|e| invalid(path, e.to_string()))?;
    if p.app != id {
        return Err(invalid(path, format!("方案的软件 ID 必须为「{id}」")));
    }
    Ok(p)
}

fn build_profiles(dir: &Path, id: &str) -> Result<Vec<ProfileRef>> {
    let mut profiles = vec![];
    if checked_child(dir)?.is_none() {
        return Ok(profiles);
    }
    for entry in fs::read_dir(dir).map_err(io_error(dir))? {
        let entry = entry.map_err(io_error(dir))?;
        let path = entry.path();
        if path.extension().is_none_or(|e| e != "toml") {
            continue;
        }
        let file = format!("apps/{id}/profiles/{}", entry.file_name().to_string_lossy());
        if !valid_file(id, &file) || !checked_child(&path)?.is_some_and(|m| m.is_file()) {
            return Err(invalid(&path, "方案文件路径无效"));
        }
        let bytes = fs::read(&path).map_err(io_error(&path))?;
        let p = parse_profile(&bytes, id, &path)?;
        profiles.push(ProfileRef {
            file,
            name: p.name,
            description: p.description,
            sha256: hex::encode(Sha256::digest(&bytes)),
        });
    }
    profiles.sort_by(|a, b| a.file.cmp(&b.file));
    Ok(profiles)
}

fn recommendations(index: Index, id: &str) -> Vec<ProfileRef> {
    index
        .apps
        .into_iter()
        .find(|e| e.id == id)
        .map(|e| e.profiles)
        .unwrap_or_default()
}
pub fn profiles(home: &Home, id: &str) -> Result<Vec<ProfileRef>> {
    Ok(recommendations(fetch(home, false)?, id))
}

pub fn profile(home: &Home, id: &str, file: &str) -> Result<crate::profile::Profile> {
    let base = base_url(home)?;
    let path = Path::new(file);
    let item = recommendations(fetch_from(home, &base, false)?, id)
        .into_iter()
        .find(|p| p.file == file)
        .ok_or_else(|| invalid(path, format!("软件「{id}」没有这份推荐方案")))?;
    let bytes = download(&base, file)?;
    if !hex::encode(Sha256::digest(&bytes)).eq_ignore_ascii_case(&item.sha256) {
        return Err(invalid(path, "方案 SHA256 校验失败"));
    }
    parse_profile(&bytes, id, path)
}

fn valid_repo(repo: &str) -> bool {
    repository(repo).is_some_and(|(canonical, _)| canonical == repo)
}

fn parse(bytes: &[u8], id: &str, path: &Path, expected: Option<&str>) -> Result<(Entry, Manifest)> {
    let manifest_sha256 = hex::encode(Sha256::digest(bytes));
    if expected.is_some_and(|hash| hash != manifest_sha256) {
        return Err(invalid(path, "目录清单 SHA256 校验失败"));
    }
    let mut doc: toml::Table = toml::from_slice(bytes)
        .map_err(|e| invalid(path, format!("清单格式错误：{}", e.message())))?;
    let source = doc
        .get_mut("source")
        .and_then(toml::Value::as_table_mut)
        .filter(|s| s.get("kind").and_then(toml::Value::as_str) == Some("github-release"))
        .ok_or_else(|| invalid(path, "目录清单的来源必须是 github-release"))?;
    let entry = source
        .remove("entry")
        .map(|v| {
            v.try_into::<String>()
                .map_err(|_| invalid(path, "source.entry 必须是字符串"))
        })
        .transpose()?;
    // 这些字段由安装器填写，普通已安装清单的解析规则保持不变。
    for key in ["tag", "sha256", "asset"] {
        source.entry(key).or_insert_with(|| "".into());
    }
    source.entry("verified").or_insert_with(|| false.into());
    let m: Manifest = doc
        .try_into()
        .map_err(|e: toml::de::Error| invalid(path, format!("清单格式错误：{}", e.message())))?;
    let m = m.checked(id).map_err(|e| invalid(path, e))?;
    let Source::GithubRelease {
        repo,
        tag,
        asset,
        sha256,
        verified,
    } = &m.source
    else {
        unreachable!()
    };
    if !valid_repo(repo) {
        return Err(invalid(path, "GitHub 仓库格式应为 owner/repo"));
    }
    if !tag.is_empty() || !sha256.is_empty() || *verified {
        return Err(invalid(
            path,
            "目录清单的 tag 和 sha256 必须留空，不能预设已校验",
        ));
    }
    let item = Entry {
        id: id.to_owned(),
        name: m.name.clone(),
        description: m.description.clone(),
        category: m.category.clone(),
        tags: m.tags.clone(),
        homepage: m.homepage.clone(),
        repo: repo.clone(),
        asset: (!asset.is_empty()).then(|| asset.clone()),
        entry,
        manifest: format!("apps/{id}/aineo.toml"),
        manifest_sha256,
        profiles: vec![],
    };
    Ok((item, m))
}

pub fn build(dir: &Path) -> Result<Index> {
    let root = registry::canonicalize(dir)
        .map_err(io_error(dir))?
        .join("apps");
    checked_child(&root)?;
    let mut apps = vec![];
    for folder in fs::read_dir(&root).map_err(io_error(&root))? {
        let folder = folder.map_err(io_error(&root))?;
        if !checked_child(&folder.path())?.is_some_and(|m| m.is_dir()) {
            continue;
        }
        let path = folder.path().join("aineo.toml");
        checked_child(&path)?;
        let bytes = fs::read(&path).map_err(io_error(&path))?;
        let mut entry = parse(&bytes, &folder.file_name().to_string_lossy(), &path, None)?.0;
        entry.profiles = build_profiles(&folder.path().join("profiles"), &entry.id)?;
        apps.push(entry);
    }
    apps.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(Index {
        version: 1,
        apps,
        stale: false,
    })
}

pub fn check(dir: &Path) -> Result<()> {
    build(dir).map(|_| ())
}

pub fn write_index(dir: &Path) -> Result<()> {
    let index = build(dir)?;
    let path = registry::canonicalize(dir)
        .map_err(io_error(dir))?
        .join("index.json");
    checked_child(&path)?;
    let json = serde_json::to_string_pretty(&index)
        .map_err(|e| invalid(&path, format!("生成目录索引失败：{e}")))?;
    crate::prefs::atomic_write(&path, &json)
}

fn base_url(home: &Home) -> Result<String> {
    #[cfg(test)]
    if std::env::var_os("AINEO_CATALOG_TEST_ROOT").is_some() {
        return Ok(std::env::var("AINEO_GITHUB_API").unwrap());
    }
    Ok(prefs::load(home)?
        .catalog_url
        .trim_end_matches('/')
        .to_owned())
}

fn download(base: &str, file: &str) -> Result<Vec<u8>> {
    let config = ureq::Agent::config_builder()
        .https_only(!cfg!(test))
        .timeout_global(Some(std::time::Duration::from_secs(20)))
        .build();
    ureq::Agent::new_with_config(config)
        .get(format!("{base}/{file}"))
        .call()
        .and_then(|mut r| r.body_mut().read_to_vec())
        .map_err(|e| invalid(Path::new(file), format!("下载失败：{e}")))
}

#[derive(Serialize, Deserialize)]
struct Cache {
    catalog_url: String,
    #[serde(flatten)]
    index: Index,
}

fn validate(index: &Index, path: &Path) -> Result<()> {
    if index.version != 1 {
        return Err(invalid(path, "不支持的目录索引版本"));
    }
    let mut seen = std::collections::HashSet::new();
    for a in &index.apps {
        let mut files = std::collections::HashSet::new();
        if a.profiles.iter().any(|r| {
            !valid_file(&a.id, &r.file)
                || !files.insert(&r.file)
                || r.sha256.len() != 64
                || !r.sha256.bytes().all(|b| b.is_ascii_hexdigit())
        }) {
            return Err(invalid(
                path,
                format!("软件「{}」的推荐方案无效或重复", a.id),
            ));
        }
        if !crate::id::is_valid_id(&a.id)
            || !seen.insert(&a.id)
            || !valid_repo(&a.repo)
            || a.manifest != format!("apps/{}/aineo.toml", a.id)
            || a.manifest_sha256.len() != 64
            || !a.manifest_sha256.bytes().all(|b| b.is_ascii_hexdigit())
        {
            return Err(invalid(
                path,
                format!("软件「{}」的目录条目无效或重复", a.id),
            ));
        }
    }
    Ok(())
}

pub fn fetch(home: &Home, force: bool) -> Result<Index> {
    fetch_from(home, &base_url(home)?, force)
}

fn fetch_from(home: &Home, base: &str, force: bool) -> Result<Index> {
    fs::create_dir_all(&home.root).map_err(io_error(&home.root))?;
    let dir = registry::canonicalize(&home.root)
        .map_err(io_error(&home.root))?
        .join("cache");
    if checked_child(&dir)?.is_none() {
        fs::create_dir(&dir).map_err(io_error(&dir))?;
    }
    let path = dir.join("catalog.json");
    let mut fallback = None;
    if let Some(meta) = checked_child(&path)? {
        let bytes = fs::read(&path).map_err(io_error(&path))?;
        let cached = serde_json::from_slice::<Cache>(&bytes)
            .map_err(|e| invalid(&path, format!("目录缓存损坏：{e}")))
            .and_then(|cache| {
                validate(&cache.index, &path)?;
                Ok(cache)
            });
        match cached {
            Ok(cache) if cache.catalog_url == base => {
                let modified = meta.modified().map_err(io_error(&path))?;
                if !force && modified.elapsed().is_ok_and(|age| age.as_secs() < 6 * 3600) {
                    return Ok(cache.index);
                }
                fallback = Some(cache.index);
            }
            Ok(_) => {}
            Err(e) => eprintln!("{e}，将重新下载"),
        }
    }
    let bytes = match download(base, "index.json") {
        Ok(bytes) => bytes,
        Err(e) => {
            if let Some(mut index) = fallback {
                eprintln!("{e}，正在使用缓存");
                index.stale = true;
                return Ok(index);
            } else {
                return Err(e);
            }
        }
    };
    let index: Index = serde_json::from_slice(&bytes)
        .map_err(|e| invalid(&path, format!("目录索引格式错误：{e}")))?;
    validate(&index, &path)?;
    let cache = Cache {
        catalog_url: base.into(),
        index,
    };
    let bytes =
        serde_json::to_vec(&cache).map_err(|e| invalid(&path, format!("生成缓存失败：{e}")))?;
    prefs::atomic_write_bytes(&path, &bytes)?;
    Ok(cache.index)
}

pub fn install(home: &Home, id: &str) -> Result<registry::App> {
    install_selected(home, id, None)
}

/// 从发现页安装时，确保安装来源仍与用户确认的卡片一致。
pub fn install_selected(
    home: &Home,
    id: &str,
    confirmed: Option<(&str, &str)>,
) -> Result<registry::App> {
    let base = base_url(home)?;
    let index = fetch_from(home, &base, false)?;
    let mut item = index
        .apps
        .into_iter()
        .find(|a| a.id == id)
        .ok_or_else(|| invalid(Path::new("index.json"), format!("软件目录中没有「{id}」")))?;
    let path = Path::new(&item.manifest);
    if confirmed.is_some_and(|(repo, hash)| repo != item.repo || hash != item.manifest_sha256) {
        return Err(invalid(path, "目录已变化，请刷新后重新确认"));
    }
    let bytes = download(&base, &item.manifest)?;
    let (actual, manifest) = parse(&bytes, id, path, Some(&item.manifest_sha256))?;
    // 方案索引独立于清单，不参与安装比对。
    item.profiles.clear();
    if actual != item {
        return Err(invalid(path, "目录清单与索引条目不一致"));
    }
    let options = crate::install::InstallOptions {
        id: Some(id.into()),
        asset: item.asset,
        entry: item.entry,
        no_verify: false,
    };
    crate::install::install_with_manifest(home, &item.repo, options, Some(manifest))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Available,
    Installed,
    Updatable,
}

#[derive(Serialize)]
pub struct ListedApp {
    #[serde(flatten)]
    pub entry: Entry,
    pub status: Status,
}

#[derive(Serialize)]
pub struct Listing {
    pub apps: Vec<ListedApp>,
    pub stale: bool,
    pub errors: Vec<registry::ScanError>,
}

pub fn list(home: &Home) -> Result<Listing> {
    list_with_refresh(home, false)
}

pub fn list_with_refresh(home: &Home, force: bool) -> Result<Listing> {
    let mut result = local_list(home, force)?;
    for app in &mut result.apps {
        if app.status == Status::Installed && update_available(home, &app.entry.id) {
            app.status = Status::Updatable;
        }
    }
    Ok(result)
}

/// 桌面先呈现本机状态，再逐项查询上游，慢请求不影响浏览。
pub fn local_list(home: &Home, force: bool) -> Result<Listing> {
    let index = fetch(home, force)?;
    let scan = registry::scan(home);
    let installed: std::collections::HashSet<_> =
        scan.apps.into_iter().map(|a| a.manifest.id).collect();
    let apps = index
        .apps
        .into_iter()
        .map(|entry| {
            let status = if installed.contains(&entry.id) {
                Status::Installed
            } else {
                Status::Available
            };
            ListedApp { entry, status }
        })
        .collect();
    Ok(Listing {
        apps,
        stale: index.stale,
        errors: scan.errors,
    })
}

pub fn update_available(home: &Home, id: &str) -> bool {
    match registry::info(home, id).and_then(|app| crate::install::has_update(&app)) {
        Ok(available) => available,
        Err(e) => {
            eprintln!("「{id}」查询更新失败：{e}");
            false
        }
    }
}

#[cfg(test)]
mod tests;
