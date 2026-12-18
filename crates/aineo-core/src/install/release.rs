use crate::{
    manifest::Source,
    registry::{Result, invalid, io_error},
};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    env,
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
};
use zip::ZipArchive;

#[derive(Deserialize)]
pub(super) struct Release {
    pub tag_name: String,
    assets: Vec<Asset>,
}
#[derive(Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
    url: Option<String>,
    digest: Option<String>,
}

fn api() -> String {
    env::var("AINEO_GITHUB_API")
        .unwrap_or_else(|_| "https://api.github.com".into())
        .trim_end_matches('/')
        .to_owned()
}

fn get(url: &str, accept: &str) -> std::result::Result<ureq::Body, ureq::Error> {
    let mut request = ureq::get(url).header("Accept", accept);
    // 仅发送给配置的 API，ureq 默认在重定向时移除 Authorization。
    if url.starts_with(&format!("{}/", api()))
        && let Ok(token) = env::var("GITHUB_TOKEN")
    {
        request = request.header("Authorization", format!("Bearer {token}"));
    }
    request.call().map(|response| response.into_body())
}

pub(super) fn latest(repo: &str, dir: &Path) -> Result<Option<Release>> {
    let url = format!("{}/repos/{repo}/releases/latest", api());
    let response = match get(&url, "application/vnd.github+json") {
        Err(ureq::Error::StatusCode(404)) => return Ok(None),
        other => other,
    };
    response
        .and_then(|mut body| body.read_json())
        .map(Some)
        .map_err(|e| invalid(dir, format!("查询 {repo} 最新 Release 失败：{e}")))
}

impl Release {
    fn select(&self, stage: &Path, requested: Option<&str>) -> Result<&Asset> {
        let mut candidates = Vec::new();
        let mut installers = false;
        for asset in &self.assets {
            let name = asset.name.to_ascii_lowercase();
            if name.ends_with(".msi")
                || (name.ends_with(".exe")
                    && (name.contains("setup") || name.contains("installer")))
            {
                installers = true;
            } else if name.ends_with(".exe") || name.ends_with(".zip") {
                candidates.push(asset);
            }
        }
        if candidates.is_empty() {
            return Err(invalid(
                stage,
                if installers {
                    "这个软件只提供安装程序，aineo 暂不支持"
                } else {
                    "没有可安装的 zip 或 exe 资产"
                },
            ));
        }
        if let Some(requested) = requested {
            return candidates
                .into_iter()
                .find(|a| a.name == requested)
                .ok_or_else(|| invalid(stage, format!("找不到可安装的资产「{requested}」")));
        }
        if let [asset] = candidates.as_slice() {
            return Ok(asset);
        }
        let mut windows = candidates.iter().filter(|a| {
            let name = a.name.to_ascii_lowercase();
            ["windows", "win", "x64", "x86_64"]
                .iter()
                .any(|s| name.contains(s))
        });
        if let (Some(asset), None) = (windows.next(), windows.next()) {
            return Ok(asset);
        }
        let names = candidates
            .iter()
            .map(|a| a.name.as_str())
            .collect::<Vec<_>>()
            .join("、");
        Err(invalid(
            stage,
            format!("请用 --asset 指定资产，候选：{names}"),
        ))
    }

    pub(super) fn prepare(
        self,
        repo: &str,
        stage: &Path,
        requested: Option<&str>,
        no_verify: bool,
    ) -> Result<Source> {
        let asset = self.select(stage, requested)?;
        if !safe_segment(&asset.name) {
            return Err(invalid(stage, "资产路径不合法"));
        }
        let path = stage.join("download");
        let sha256 = asset.download(&path, no_verify)?;
        let payload = stage.join("app");
        fs::create_dir(&payload).map_err(io_error(&payload))?;
        if asset.name.to_ascii_lowercase().ends_with(".zip") {
            extract(&path, &payload)?;
            fs::remove_file(&path).map_err(io_error(&path))?;
        } else {
            let dest = payload.join(&asset.name);
            fs::rename(&path, &dest).map_err(io_error(&dest))?;
        }
        Ok(Source::GithubRelease {
            repo: repo.to_owned(),
            tag: self.tag_name.clone(),
            asset: asset.name.clone(),
            verified: asset.digest.is_some(),
            sha256,
        })
    }
}

impl Asset {
    fn download(&self, path: &Path, no_verify: bool) -> Result<String> {
        let expected =
            match self.digest.as_deref() {
                Some(digest) => Some(digest.strip_prefix("sha256:").ok_or_else(|| {
                    invalid(path, format!("{} 的校验算法不是 sha256", self.name))
                })?),
                None if no_verify => None,
                None => {
                    return Err(invalid(
                        path,
                        format!("{} 没有 SHA256 校验值，需明确指定 --no-verify", self.name),
                    ));
                }
            };
        let url = if env::var_os("GITHUB_TOKEN").is_some() {
            self.url.as_ref().unwrap_or(&self.browser_download_url)
        } else {
            &self.browser_download_url
        };
        let mut body = get(url, "application/octet-stream")
            .map_err(|e| invalid(path, format!("下载 {} 失败：{e}", self.name)))?;
        let mut reader = body.as_reader();
        let mut file = File::create_new(path).map_err(io_error(path))?;
        let mut hash = Sha256::new();
        let mut buffer = [0; 32768];
        loop {
            let n = reader.read(&mut buffer).map_err(io_error(path))?;
            if n == 0 {
                break;
            }
            file.write_all(&buffer[..n]).map_err(io_error(path))?;
            hash.update(&buffer[..n]);
        }
        let Some(expected) = expected else {
            return Ok(String::new());
        };
        let computed = hex::encode(hash.finalize());
        if !computed.eq_ignore_ascii_case(expected) {
            return Err(invalid(
                path,
                format!("{} 的 SHA256 校验值不一致", self.name),
            ));
        }
        Ok(computed)
    }
}

pub(super) fn safe_segment(s: &str) -> bool {
    !s.is_empty() && !s.ends_with(['.', ' ']) && !s.contains(['/', '\\', ':', '\0'])
}

fn extract(path: &Path, payload: &Path) -> Result<()> {
    let bad_zip = |e| invalid(path, format!("无法读取 zip：{e}"));
    let mut archive =
        ZipArchive::new(File::open(path).map_err(io_error(path))?).map_err(bad_zip)?;
    let mut entries = Vec::new();
    for i in 0..archive.len() {
        let file = archive.by_index(i).map_err(bad_zip)?;
        let name = file.name().map_err(bad_zip)?;
        let relative = name.trim_end_matches(['/', '\\']);
        let parts = relative.split(['/', '\\']).filter(|p| *p != ".");
        if file.is_symlink() || file.enclosed_name().is_none() || !parts.clone().all(safe_segment) {
            return Err(invalid(path, format!("压缩包路径不安全：{name}")));
        }
        let relative = parts.collect::<PathBuf>();
        if relative.as_os_str().is_empty() {
            if file.is_dir() {
                continue;
            }
            return Err(invalid(path, format!("压缩包路径为空：{name}")));
        }
        entries.push((i, relative, file.is_dir()));
    }
    let flatten = entries.first().is_some_and(|(_, first, _)| {
        let top = first.components().next().unwrap();
        entries
            .iter()
            .all(|(_, p, dir)| p.starts_with(top) && (*dir || p.components().count() > 1))
    });
    for (i, relative, dir) in entries {
        let dest = payload.join(
            relative
                .components()
                .skip(usize::from(flatten))
                .collect::<PathBuf>(),
        );
        let parent = if dir { &dest } else { dest.parent().unwrap() };
        fs::create_dir_all(parent).map_err(io_error(parent))?;
        if !dir {
            let mut file = archive.by_index(i).map_err(bad_zip)?;
            let mut output = File::create_new(&dest).map_err(io_error(&dest))?;
            io::copy(&mut file, &mut output).map_err(io_error(&dest))?;
        }
    }
    Ok(())
}
