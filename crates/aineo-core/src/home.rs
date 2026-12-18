use std::{
    ffi::OsStr,
    path::{Path, PathBuf},
};

pub fn resolve_home(env_home: Option<&OsStr>, exe: &Path) -> PathBuf {
    env_home
        .map(PathBuf::from)
        .unwrap_or_else(|| exe.parent().unwrap_or(exe).to_owned())
}

#[derive(Debug, Clone)]
pub struct Home {
    pub root: PathBuf,
}

impl Home {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn apps_dir(&self) -> PathBuf {
        self.root.join("apps")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{ffi::OsStr, path::Path};

    #[test]
    fn 没设环境变量时总目录是exe所在文件夹() {
        // 场景：没有指定根目录时，按可执行文件位置确定根目录
        assert_eq!(
            resolve_home(None, Path::new("portable/aineo.exe")),
            Path::new("portable")
        );
    }

    #[test]
    fn 设了环境变量时总目录用它() {
        // 场景：指定了根目录时，优先使用环境变量并在其下查找 apps
        let root = resolve_home(Some(OsStr::new("data")), Path::new("bin/aineo.exe"));
        assert_eq!(root, Path::new("data"));
        assert_eq!(Home::new(root).apps_dir(), Path::new("data/apps"));
    }
}
