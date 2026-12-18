use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Serialize, Deserialize)]
pub struct Manifest {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub description: String,
    /// 标签：GUI 按它分组；没有标签的归「未分类」。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    pub run: Run,
    pub source: Source,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Run {
    pub program: String,
    #[serde(default)]
    pub args: Vec<String>,
    pub cwd: PathBuf,
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Source {
    Local {
        path: PathBuf,
    },
    Copy,
    GithubRelease {
        repo: String,
        tag: String,
        asset: String,
        sha256: String,
        verified: bool,
    },
    Git {
        url: String,
        rev: String,
    },
}

impl Source {
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Local { .. } => "local",
            Self::Copy => "copy",
            Self::GithubRelease { .. } => "github-release",
            Self::Git { .. } => "git",
        }
    }
}

impl Manifest {
    pub(crate) fn parse(text: &str, folder: &str) -> Result<Self, String> {
        let manifest: Self =
            toml::from_str(text).map_err(|e| format!("清单格式错误：{}", e.message()))?;
        if !crate::id::is_valid_id(&manifest.id) || manifest.id != folder {
            return Err(format!(
                "软件 ID「{}」不合法或与文件夹名不一致",
                manifest.id
            ));
        }
        if manifest.run.program.trim().is_empty() {
            return Err("入口 run.program 不能为空".into());
        }
        Ok(manifest)
    }
}
