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

#[derive(Default)]
struct Target {
    native: bool,
    msvc: bool,
    gnu: bool,
}

fn target(name: &str, arch: &str) -> Option<Target> {
    let name = name
        .to_ascii_lowercase()
        .replace("x86_64", "x64")
        .replace("x86-64", "x64");
    let mut target = Target::default();
    for word in name.split(|c: char| !c.is_alphanumeric()) {
        let platform = match word {
            "linux" | "darwin" | "macos" | "mac" | "osx" | "apple" | "android" | "freebsd" => {
                return None;
            }
            "x64" | "amd64" | "win64" => "x86_64",
            "arm64" | "aarch64" => "aarch64",
            "i686" | "i386" | "x86" | "win32" | "ia32" => "x86",
            "msvc" => {
                target.msvc = true;
                continue;
            }
            "gnu" => {
                target.gnu = true;
                continue;
            }
            _ => continue,
        };
        if platform != arch {
            return None;
        }
        target.native = true;
    }
    Some(target)
}

impl Release {
    fn select(&self, stage: &Path, requested: Option<&str>, arch: &str) -> Result<&Asset> {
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
        let mut matches = candidates
            .iter()
            .filter_map(|&asset| target(&asset.name, arch).map(|t| (asset, t)))
            .collect::<Vec<_>>();
        if matches.iter().any(|(_, t)| t.native) {
            matches.retain(|(_, t)| t.native);
        }
        if matches.iter().any(|(_, t)| t.msvc) {
            matches.retain(|(_, t)| !t.gnu || t.msvc);
        }
        if let [(asset, _)] = matches.as_slice() {
            return Ok(asset);
        }
        if !matches.is_empty() {
            candidates = matches.into_iter().map(|(asset, _)| asset).collect();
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
        let asset = self.select(stage, requested, env::consts::ARCH)?;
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

#[cfg(test)]
mod tests {
    use super::*;

    const RG: [&str; 4] = [
        "ripgrep-16.0.0-aarch64-pc-windows-msvc.zip",
        "ripgrep-16.0.0-i686-pc-windows-msvc.zip",
        "ripgrep-16.0.0-x86_64-pc-windows-gnu.zip",
        "ripgrep-16.0.0-x86_64-pc-windows-msvc.zip",
    ];

    fn pick(names: &[&str], arch: &str, requested: Option<&str>) -> Result<String> {
        let assets = names
            .iter()
            .map(|name| Asset {
                name: name.to_string(),
                browser_download_url: String::new(),
                url: None,
                digest: None,
            })
            .collect::<Vec<_>>();
        Release {
            tag_name: String::new(),
            assets,
        }
        .select(Path::new("stage"), requested, arch)
        .map(|a| a.name.clone())
    }

    #[test]
    fn 按本机架构和msvc挑资产() {
        // 场景：ripgrep 有四个 Windows 构建，x86_64 机器选同架构的 msvc（issue #003）
        assert_eq!(
            pick(&RG, "x86_64", None).unwrap(),
            "ripgrep-16.0.0-x86_64-pc-windows-msvc.zip"
        );
    }

    #[test]
    fn arm64机器挑arm64资产() {
        // 场景：同一组构建在 ARM64 机器上选 aarch64
        assert_eq!(
            pick(&RG, "aarch64", None).unwrap(),
            "ripgrep-16.0.0-aarch64-pc-windows-msvc.zip"
        );
    }

    #[test]
    fn darwin不算windows() {
        // 场景：同架构有 Darwin 和 Windows 构建，只选 Windows
        assert_eq!(
            pick(
                &["tool-darwin-x64.zip", "tool-windows-x64.zip"],
                "x86_64",
                None
            )
            .unwrap(),
            "tool-windows-x64.zip"
        );
    }

    #[test]
    fn win64和win32按架构区分() {
        // 场景：两个版本分别标明位数，x86_64 机器选 win64
        assert_eq!(
            pick(&["app-win64.zip", "app-win32.zip"], "x86_64", None).unwrap(),
            "app-win64.zip"
        );
    }

    #[test]
    fn 没有本机架构时用无架构资产() {
        // 场景：只有 ARM64 和通用包时，x86_64 机器选通用包
        assert_eq!(
            pick(&["app-arm64.zip", "app.zip"], "x86_64", None).unwrap(),
            "app.zip"
        );
    }

    #[test]
    fn 仍有多个时只列筛剩的候选() {
        // 场景：两个 x64 包仍有歧义，提示手选且不列其他架构
        let err = pick(&["a-x64.zip", "app-arm64.zip", "b-x64.zip"], "x86_64", None)
            .unwrap_err()
            .to_string();
        assert!(
            err.ends_with("请用 --asset 指定资产，候选：a-x64.zip、b-x64.zip"),
            "{err}"
        );
    }

    #[test]
    fn 指定资产时不自动挑选() {
        // 场景：显式指定其他架构的文件时，按原名精确匹配
        assert_eq!(
            pick(
                &["app-arm64.zip", "app-x64.zip"],
                "x86_64",
                Some("app-arm64.zip")
            )
            .unwrap(),
            "app-arm64.zip"
        );
    }

    #[test]
    fn 独立的x86才是32位() {
        // 场景：x86 的两种 64 位组合写法都不匹配 32 位机器
        assert_eq!(
            pick(&["a-x86_64.zip", "a-X86-64.zip", "a-x86.exe"], "x86", None).unwrap(),
            "a-x86.exe"
        );
    }

    #[test]
    fn 无匹配时列全部可安装资产() {
        // 场景：架构或系统都不匹配时，列出所有可手选的包
        let err = pick(
            &["a-linux-x64.zip", "b-arm64.exe", "setup.exe"],
            "x86_64",
            None,
        )
        .unwrap_err()
        .to_string();
        assert!(
            err.ends_with("请用 --asset 指定资产，候选：a-linux-x64.zip、b-arm64.exe"),
            "{err}"
        );
    }
}
