use super::{Board, Kind, Resource, builtin, line};
use crate::{
    home::Home,
    registry::{Result, checked_child, invalid},
};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    env, fs,
    path::{Path, PathBuf},
};

#[derive(Default, Serialize)]
pub struct Discovery {
    pub resources: Vec<Resource>,
    pub warnings: Vec<String>,
    pub skills: &'static [builtin::Skill],
}

impl Discovery {
    fn add(&mut self, kind: Kind, name: &str, target: String) {
        if self
            .resources
            .iter()
            .any(|r| r.kind == kind && r.target.eq_ignore_ascii_case(&target))
        {
            return;
        }
        let name = name.trim();
        if line(Path::new("tools"), name, 80).is_err()
            || line(Path::new("tools"), &target, 2048).is_err()
        {
            self.warnings
                .push(format!("已跳过名称或路径无效的工具：{name}"));
            return;
        }
        let digest = Sha256::digest(format!("{kind:?}:{target}"));
        let id = format!("auto-{}", hex::encode(&digest[..10]));
        self.resources.push(Resource {
            id,
            name: name.to_owned(),
            kind,
            target,
        });
    }

    fn scan(&mut self, dir: &Path, kind: Kind) {
        let entries = match fs::read_dir(dir) {
            Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return,
            Err(e) => {
                self.warnings.push(format!("{}：{e}", dir.display()));
                return;
            }
        };
        for entry in entries {
            let entry = match entry {
                Ok(entry) => entry,
                Err(e) => {
                    self.warnings.push(format!("{}：{e}", dir.display()));
                    continue;
                }
            };
            let path = entry.path();
            let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
                continue;
            };
            if name.starts_with('.') {
                continue;
            }
            let check = |file: &Path| checked_child(file).map(|m| m.is_some_and(|m| m.is_file()));
            let result = (|| -> Result<()> {
                if kind == Kind::Component && checked_child(&path)?.is_some_and(|m| m.is_dir()) {
                    self.add(kind, name, path.to_string_lossy().into_owned());
                } else if kind == Kind::Skill && checked_child(&path)?.is_some_and(|m| m.is_dir()) {
                    let file = path.join("SKILL.md");
                    if check(&file)? {
                        self.add(kind, name, file.to_string_lossy().into_owned())
                    }
                } else if kind == Kind::Device
                    && let Some(avd) = name.strip_suffix(".ini")
                    && check(&path)?
                {
                    self.add(kind, &format!("Android 模拟器 · {avd}"), avd.to_owned());
                }
                Ok(())
            })();
            if let Err(e) = result {
                self.warnings.push(e.to_string())
            }
        }
    }
    fn environment(&mut self, name: &str, path: &Path) {
        match dunce::canonicalize(path) {
            Ok(path) => self.add(Kind::Environment, name, path.to_string_lossy().into_owned()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
            Err(e) => self.warnings.push(format!("{name}：{e}")),
        }
    }
}

pub fn discover(home: &Home) -> Result<Discovery> {
    let board = super::load(home)?;
    Ok(scan(home, &board))
}

pub(super) fn scan(home: &Home, board: &Board) -> Discovery {
    let mut out = Discovery {
        skills: builtin::SKILLS,
        ..Default::default()
    };
    for skill in builtin::SKILLS {
        out.resources.push(Resource {
            id: format!("builtin-{}", skill.key),
            name: skill.name.into(),
            target: format!("builtin:{}", skill.key),
            kind: Kind::Skill,
        });
    }
    out.scan(&home.root.join("components"), Kind::Component);
    let mut skills = vec![home.root.join("skills")];
    let mut avds = vec![home.root.join("android-avd")];
    let var = |key: &str| {
        env::var_os(key)
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
    };
    if let Some(user) = env::home_dir() {
        for dir in [".agents/skills", ".codex/skills", ".claude/skills"] {
            skills.push(user.join(dir))
        }
        avds.push(user.join(".android/avd"));
    }
    for key in ["CODEX_HOME", "CLAUDE_CONFIG_DIR"] {
        if let Some(base) = var(key) {
            skills.push(base.join("skills"));
        }
    }
    if let Some(dir) = var("ANDROID_AVD_HOME") {
        avds.push(dir)
    }
    if let Some(dir) = var("ANDROID_USER_HOME") {
        avds.push(dir.join("avd"))
    }
    if let Some(sdk) = var("ANDROID_HOME").or_else(|| var("ANDROID_SDK_ROOT")) {
        out.environment("Android SDK", &sdk);
        if let Some(parent) = sdk.parent() {
            avds.push(parent.join("android-avd"));
        }
    }
    for (command, name) in [
        ("adb", "Android ADB"),
        ("java", "Java"),
        ("node", "Node.js"),
        ("cargo", "Rust Cargo"),
        ("git", "Git"),
    ] {
        if let Ok(file) = which::which(command) {
            if command == "adb"
                && let Some(root) = file.parent().and_then(Path::parent)
            {
                let sdk = if root.join("platforms").is_dir() {
                    root.to_owned()
                } else {
                    root.join("android-sdk")
                };
                if sdk.join("platforms").is_dir() {
                    out.environment("Android SDK", &sdk);
                }
                avds.push(root.join("android-avd"));
                if let Some(parent) = sdk.parent() {
                    avds.push(parent.join("android-avd"))
                }
            }
            out.environment(name, &file);
        }
    }
    for (dirs, kind) in [(skills, Kind::Skill), (avds, Kind::Device)] {
        let mut visited = std::collections::HashSet::new();
        for dir in dirs {
            if visited.insert(dir.clone()) {
                out.scan(&dir, kind);
            }
        }
    }
    out.resources.retain(|r| {
        !board
            .resources
            .iter()
            .any(|known| known.kind == r.kind && known.target.eq_ignore_ascii_case(&r.target))
    });
    out.resources
        .sort_by(|a, b| a.name.cmp(&b.name).then(a.id.cmp(&b.id)));
    let mut names: std::collections::HashSet<_> = board
        .resources
        .iter()
        .map(|r| r.name.to_lowercase())
        .collect();
    for r in &mut out.resources {
        let base = r.name.chars().take(70).collect::<String>();
        let mut n = 1;
        while !names.insert(r.name.to_lowercase()) {
            n += 1;
            r.name = format!("{base} ({n})");
        }
    }
    out
}

pub(super) fn bind(home: &Home, board: &mut Board, ids: &[String]) -> Result<()> {
    let missing: Vec<_> = ids
        .iter()
        .filter(|id| {
            (id.starts_with("auto-") || id.starts_with("builtin-"))
                && !board.resources.iter().any(|r| r.id == **id)
        })
        .collect();
    if missing.is_empty() {
        return Ok(());
    }
    let found = scan(home, board);
    let selected: Vec<_> = found
        .resources
        .into_iter()
        .filter(|r| missing.contains(&&r.id))
        .collect();
    if selected.len() != missing.len() {
        return Err(invalid(&home.root, "元工具已变化，请重新扫描并选择"));
    }
    board.resources.extend(selected);
    Ok(())
}
