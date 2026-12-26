//! 全局快捷键占用者推断：纯状态机加根目录 `hotkeys.json` 持久化。
use crate::{
    home::Home,
    hotkeys::Combo,
    prefs,
    registry::{Result, checked_child, invalid, io_error},
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Process {
    pub pid: u32,
    pub started_at: u64,
    pub program: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Owner {
    #[serde(default)]
    pub candidates: Vec<String>,
    #[serde(default)]
    pub certain: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Observation {
    pub now: u64,
    pub occupied: BTreeSet<Combo>,
    pub processes: Vec<Process>,
}

#[derive(Debug, Clone)]
struct Software {
    program: String,
    started_at: u64,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct SavedFile {
    #[serde(default)]
    owners: Vec<SavedEntry>,
}

#[derive(Debug, Serialize, Deserialize)]
struct SavedEntry {
    combo: Combo,
    candidates: Vec<String>,
    #[serde(default)]
    certain: bool,
}

/// 组合释放后，等这么久看有没有软件退出：有的软件先放开快捷键，过一会儿才退出。
const EXIT_GRACE_SECONDS: u64 = 5;

#[derive(Debug)]
struct Release {
    first_at: u64,
    at: u64,
    previous: Vec<String>,
}

#[derive(Debug, Default)]
pub struct Tracker {
    released: BTreeMap<Combo, Release>,
    saved: BTreeMap<Combo, Owner>,
    started: bool,
    previous_occupied: BTreeSet<Combo>,
    previous_software: BTreeMap<String, Software>,
    first_seen: BTreeMap<Combo, u64>,
    owners: BTreeMap<Combo, Owner>,
}

/// 用于同一程序多个进程归并和持久化核对；Windows 路径不区分大小写和分隔符。
pub(crate) fn program_key(program: &str) -> String {
    program.trim().replace('\\', "/").to_ascii_lowercase()
}

/// 软件显示名取程序文件名去掉扩展名。
pub(crate) fn program_name(program: &str) -> String {
    let file = program.rsplit(['/', '\\']).next().unwrap_or(program);
    match file.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() && !ext.is_empty() => stem.to_owned(),
        _ => file.to_owned(),
    }
}

fn is_windows_program(program: &str) -> bool {
    let key = program_key(program);
    let mut roots = Vec::new();
    if let Some(root) = std::env::var_os("SystemRoot").or_else(|| std::env::var_os("WINDIR")) {
        roots.push(program_key(&root.to_string_lossy()));
    }
    if !roots
        .iter()
        .any(|root| root.trim_end_matches('/') == "c:/windows")
    {
        roots.push("c:/windows".into());
    }
    roots.iter().any(|root| {
        let root = root.trim_end_matches('/');
        key == root || key.starts_with(&format!("{root}/"))
    })
}

fn software_map(processes: &[Process]) -> BTreeMap<String, Software> {
    let mut map: BTreeMap<String, Software> = BTreeMap::new();
    for process in processes {
        let key = program_key(&process.program);
        if key.is_empty() {
            continue;
        }
        match map.get_mut(&key) {
            Some(found) => {
                if process.started_at < found.started_at {
                    found.started_at = process.started_at;
                    found.program = process.program.clone();
                }
            }
            None => {
                map.insert(
                    key,
                    Software {
                        program: process.program.clone(),
                        started_at: process.started_at,
                    },
                );
            }
        }
    }
    map
}

pub(crate) fn signature(processes: &[Process]) -> BTreeMap<String, u64> {
    software_map(processes)
        .into_iter()
        .filter(|(_, software)| !is_windows_program(&software.program))
        .map(|(key, software)| (key, software.started_at))
        .collect()
}

/// 只保留仍被占用且记录中的软件仍在运行的占用者；软件不在了视为换了人。
pub(crate) fn adopt(
    saved: &BTreeMap<Combo, Owner>,
    occupied: &BTreeSet<Combo>,
    processes: &[Process],
) -> BTreeMap<Combo, Owner> {
    let current = software_map(processes);
    let mut result = BTreeMap::new();
    for (combo, owner) in saved {
        if !occupied.contains(combo) {
            continue;
        }
        let candidates = still_running(&owner.candidates, &current);
        if candidates.is_empty() {
            continue;
        }
        result.insert(
            *combo,
            Owner {
                candidates,
                certain: owner.certain,
            },
        );
    }
    result
}

fn still_running(candidates: &[String], current: &BTreeMap<String, Software>) -> Vec<String> {
    candidates
        .iter()
        .filter(|program| current.contains_key(&program_key(program)))
        .cloned()
        .collect()
}

fn recent_starters(software: &BTreeMap<String, Software>, now: u64) -> Vec<String> {
    software
        .values()
        .filter(|item| {
            item.started_at <= now
                && now - item.started_at <= 15
                && !is_windows_program(&item.program)
        })
        .map(|item| item.program.clone())
        .collect()
}

fn narrow(previous: &[String], evidence: &[String]) -> Vec<String> {
    let previous_keys: BTreeSet<String> = previous
        .iter()
        .map(|program| program_key(program))
        .collect();
    let intersection: Vec<String> = evidence
        .iter()
        .filter(|program| previous_keys.contains(&program_key(program)))
        .cloned()
        .collect();
    if intersection.is_empty() {
        evidence.to_vec()
    } else {
        intersection
    }
}

impl Tracker {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_saved(saved: BTreeMap<Combo, Owner>) -> Self {
        Self {
            saved,
            ..Self::default()
        }
    }

    pub fn owners(&self) -> &BTreeMap<Combo, Owner> {
        &self.owners
    }

    pub fn observe(&mut self, observation: &Observation) -> BTreeMap<Combo, Owner> {
        let now = observation.now;
        let current = software_map(&observation.processes);
        if self.started {
            self.track_releases(observation, &current);
            self.track_occupations(observation, &current);
        } else {
            self.started = true;
            self.restore(observation, &current);
        }
        for &combo in &observation.occupied {
            self.first_seen.entry(combo).or_insert(now);
        }
        self.previous_occupied = observation.occupied.clone();
        self.previous_software = current;
        self.owners.clone()
    }

    /// 首次观察：不知道组合是什么时候被占用的，只核对记录，不按启动时间猜。
    /// 暂时没被占用的组合原样留着，等软件再打开时用。
    fn restore(&mut self, observation: &Observation, current: &BTreeMap<String, Software>) {
        for (combo, owner) in std::mem::take(&mut self.saved) {
            let owner = if observation.occupied.contains(&combo) {
                let candidates = still_running(&owner.candidates, current);
                Owner {
                    certain: owner.certain && !candidates.is_empty(),
                    candidates,
                }
            } else {
                owner
            };
            self.owners.insert(combo, owner);
        }
        for &combo in &observation.occupied {
            self.owners.entry(combo).or_default();
        }
    }

    fn track_releases(&mut self, observation: &Observation, current: &BTreeMap<String, Software>) {
        let now = observation.now;
        for combo in self.previous_occupied.difference(&observation.occupied) {
            let previous = self.owners.insert(*combo, Owner::default());
            self.released.insert(
                *combo,
                Release {
                    first_at: self.first_seen.remove(combo).unwrap_or(now),
                    at: now,
                    previous: previous.unwrap_or_default().candidates,
                },
            );
        }
        self.released
            .retain(|_, release| now.saturating_sub(release.at) <= EXIT_GRACE_SECONDS);
        // 同一程序的启动时间变晚，说明原来的进程已经退出，又开了新的。
        let exited: Vec<&Software> = self
            .previous_software
            .iter()
            .filter(|(key, software)| {
                !is_windows_program(&software.program)
                    && current
                        .get(*key)
                        .is_none_or(|found| found.started_at > software.started_at)
            })
            .map(|(_, software)| software)
            .collect();
        let owners = &mut self.owners;
        self.released.retain(|combo, release| {
            let evidence: Vec<String> = exited
                .iter()
                .filter(|software| software.started_at <= release.first_at)
                .map(|software| software.program.clone())
                .collect();
            if evidence.is_empty() {
                return true;
            }
            let candidates = narrow(&release.previous, &evidence);
            owners.insert(
                *combo,
                Owner {
                    certain: candidates.len() == 1,
                    candidates,
                },
            );
            false
        });
    }

    fn track_occupations(
        &mut self,
        observation: &Observation,
        current: &BTreeMap<String, Software>,
    ) {
        for &combo in &observation.occupied {
            let owner = self.owners.remove(&combo).unwrap_or_default();
            let running = still_running(&owner.candidates, current);
            let owner = if self.previous_occupied.contains(&combo)
                || (owner.certain && !running.is_empty())
            {
                // 退出了组合却还被占用的，不是占用者；认定过的软件重新打开，仍算认定。
                Owner {
                    certain: owner.certain && !running.is_empty(),
                    candidates: running,
                }
            } else {
                let evidence = recent_starters(current, observation.now);
                Owner {
                    candidates: if evidence.is_empty() {
                        running
                    } else {
                        narrow(&owner.candidates, &evidence)
                    },
                    certain: false,
                }
            };
            self.released.remove(&combo);
            self.owners.insert(combo, owner);
        }
    }
}

fn path(home: &Home) -> std::path::PathBuf {
    home.root.join("hotkeys.json")
}

fn read(home: &Home) -> std::result::Result<BTreeMap<Combo, Owner>, String> {
    let path = path(home);
    let Some(meta) = checked_child(&path).map_err(|e| e.to_string())? else {
        return Ok(BTreeMap::new());
    };
    if !meta.is_file() {
        return Err(format!(
            "快捷键占用记录「{}」不是普通文件，已忽略并重新开始",
            path.display()
        ));
    }
    let text = std::fs::read_to_string(&path).map_err(|e| {
        format!(
            "无法读取快捷键占用记录「{}」：{e}，已忽略并重新开始",
            path.display()
        )
    })?;
    let file: SavedFile = serde_json::from_str(&text).map_err(|e| {
        format!(
            "快捷键占用记录「{}」损坏：{e}，已忽略并重新开始",
            path.display()
        )
    })?;
    let mut owners = BTreeMap::new();
    for entry in file.owners {
        if !entry.candidates.is_empty() {
            owners.insert(
                entry.combo,
                Owner {
                    candidates: entry.candidates,
                    certain: entry.certain,
                },
            );
        }
    }
    Ok(owners)
}

/// 读取根目录 `hotkeys.json`。文件损坏或无法读取时提示并当作空记录，不影响其他功能。
pub fn load(home: &Home) -> BTreeMap<Combo, Owner> {
    match read(home) {
        Ok(owners) => owners,
        Err(reason) => {
            eprintln!("{reason}");
            BTreeMap::new()
        }
    }
}

/// 原子写入根目录 `hotkeys.json`，只保存有候选的记录。
pub fn save(home: &Home, owners: &BTreeMap<Combo, Owner>) -> Result<()> {
    let path = path(home);
    if let Some(meta) = checked_child(&path)?
        && !meta.is_file()
    {
        return Err(invalid(&path, "快捷键占用记录必须是普通文件"));
    }
    let file = SavedFile {
        owners: owners
            .iter()
            .filter(|(_, owner)| !owner.candidates.is_empty())
            .map(|(combo, owner)| SavedEntry {
                combo: *combo,
                candidates: owner.candidates.clone(),
                certain: owner.certain,
            })
            .collect(),
    };
    let text = serde_json::to_string_pretty(&file)
        .map_err(|e| invalid(&path, format!("无法生成快捷键占用记录：{e}")))?;
    std::fs::create_dir_all(&home.root).map_err(io_error(&home.root))?;
    prefs::atomic_write(&path, &text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::home::Home;

    fn combo() -> Combo {
        Combo::parse("Ctrl+Alt+K").unwrap()
    }

    fn process(pid: u32, started_at: u64, program: &str) -> Process {
        Process {
            pid,
            started_at,
            program: program.into(),
        }
    }

    fn observation(now: u64, occupied: &[Combo], processes: Vec<Process>) -> Observation {
        Observation {
            now,
            occupied: occupied.iter().copied().collect(),
            processes,
        }
    }

    #[test]
    fn 退出时释放认定占用者() {
        // 场景：软件运行并占用组合，之后软件退出且组合同时释放，认定退出的软件是占用者
        let key = combo();
        let app = process(10, 100, r"C:\Tools\snip\snip.exe");
        let mut tracker = Tracker::new();
        tracker.observe(&observation(120, &[key], vec![app]));
        let owners = tracker.observe(&observation(130, &[], vec![]));
        let owner = owners.get(&key).unwrap();
        assert_eq!(owner.candidates, vec![r"C:\Tools\snip\snip.exe"]);
        assert!(owner.certain);
    }

    #[test]
    fn 启动时占用先标可能() {
        // 场景：软件启动后组合被占用，先标为可能是它；软件退出且组合释放后变为确定
        let key = combo();
        let app = process(10, 98, r"C:\Tools\snip\snip.exe");
        let mut tracker = Tracker::new();
        tracker.observe(&observation(90, &[], vec![]));
        let first = tracker.observe(&observation(100, &[key], vec![app]));
        let possible = first.get(&key).unwrap();
        assert_eq!(possible.candidates, vec![r"C:\Tools\snip\snip.exe"]);
        assert!(!possible.certain);
        let owners = tracker.observe(&observation(110, &[], vec![]));
        let certain = owners.get(&key).unwrap();
        assert_eq!(certain.candidates, vec![r"C:\Tools\snip\snip.exe"]);
        assert!(certain.certain);
    }

    #[test]
    fn 多次观察缩小范围() {
        // 场景：两个软件同时退出时列出两个候选，下次只有一个退出，取交集缩小为一个
        let key = combo();
        let a = process(10, 50, r"C:\Tools\a\a.exe");
        let b = process(20, 60, r"C:\Tools\b\b.exe");
        let mut tracker = Tracker::new();
        tracker.observe(&observation(100, &[key], vec![a.clone(), b.clone()]));
        let owners = tracker.observe(&observation(110, &[], vec![]));
        let first = owners.get(&key).unwrap();
        assert_eq!(first.candidates.len(), 2);
        assert!(!first.certain);

        let a2 = process(11, 118, r"C:\Tools\a\a.exe");
        let b2 = process(21, 119, r"C:\Tools\b\b.exe");
        tracker.observe(&observation(120, &[key], vec![a2, b2.clone()]));
        let owners = tracker.observe(&observation(130, &[], vec![b2]));
        let narrowed = owners.get(&key).unwrap();
        assert_eq!(narrowed.candidates, vec![r"C:\Tools\a\a.exe"]);
        assert!(narrowed.certain);
    }

    #[test]
    fn 短命进程不算候选() {
        // 场景：组合被占用之后才启动的短命令行程序也退出，不把它当作占用者候选
        let key = combo();
        let owner_app = process(10, 50, r"C:\Tools\snip\snip.exe");
        let tool = process(20, 102, r"C:\Tools\cmdline\cli.exe");
        let mut tracker = Tracker::new();
        tracker.observe(&observation(100, &[key], vec![owner_app.clone()]));
        tracker.observe(&observation(
            105,
            &[key],
            vec![owner_app.clone(), tool.clone()],
        ));
        let owners = tracker.observe(&observation(110, &[], vec![]));
        let owner = owners.get(&key).unwrap();
        assert_eq!(owner.candidates, vec![r"C:\Tools\snip\snip.exe"]);
        assert!(owner.certain);
    }

    #[test]
    fn 自行释放不推断() {
        // 场景：没有软件退出而组合变为空闲，说明软件自己改了快捷键，不推断占用者
        let key = combo();
        let app = process(10, 50, r"C:\Tools\snip\snip.exe");
        let mut tracker = Tracker::new();
        tracker.observe(&observation(100, &[key], vec![app.clone()]));
        let owners = tracker.observe(&observation(110, &[], vec![app]));
        let owner = owners.get(&key).unwrap();
        assert!(owner.candidates.is_empty());
        assert!(!owner.certain);
    }

    #[test]
    fn 记住的占用者会核对() {
        // 场景：重新打开后仍记得占用者；记录中的软件没运行而组合仍被占用时回到未知
        let tmp = tempfile::tempdir().unwrap();
        let home = Home::new(tmp.path());
        let key = combo();
        let program = r"C:\Tools\snip\snip.exe";
        let app = process(10, 50, program);
        let mut tracker = Tracker::new();
        tracker.observe(&observation(100, &[key], vec![app.clone()]));
        let owners = tracker.observe(&observation(110, &[], vec![]));
        save(&home, &owners).unwrap();

        let saved = load(&home);
        let mut reopened = Tracker::with_saved(saved);
        let owners = reopened.observe(&observation(200, &[key], vec![process(20, 190, program)]));
        let remembered = owners.get(&key).unwrap();
        assert_eq!(remembered.candidates, vec![program]);
        assert!(remembered.certain);

        let saved = load(&home);
        let mut reopened = Tracker::with_saved(saved);
        let owners = reopened.observe(&observation(
            200,
            &[key],
            vec![process(30, 50, r"C:\Tools\other\other.exe")],
        ));
        let unknown = owners.get(&key).unwrap();
        assert!(unknown.candidates.is_empty());
        assert!(!unknown.certain);
    }

    #[test]
    fn 认定过的软件重新打开仍算认定() {
        // 场景：认定占用者后它重新打开并再次占用，不管 aineo 有没有重开过，都直接显示为确定
        let tmp = tempfile::tempdir().unwrap();
        let home = Home::new(tmp.path());
        let key = combo();
        let program = r"C:\Tools\snip\snip.exe";
        let known = Owner {
            candidates: vec![program.into()],
            certain: true,
        };
        let mut tracker = Tracker::new();
        tracker.observe(&observation(100, &[key], vec![process(10, 50, program)]));
        let owners = tracker.observe(&observation(110, &[], vec![]));
        save(&home, &owners).unwrap();
        let other = process(21, 199, r"C:\Tools\other\other.exe");
        let again = observation(200, &[key], vec![process(20, 198, program), other]);
        assert_eq!(tracker.observe(&again)[&key], known);

        let mut reopened = Tracker::with_saved(load(&home));
        let owners = reopened.observe(&observation(150, &[], vec![]));
        assert_eq!(owners[&key], known, "没被占用时也要留着记录");
        assert_eq!(reopened.observe(&again)[&key], known);
    }

    #[test]
    fn 首次观察不按启动时间猜() {
        // 场景：aineo 打开时组合早已被占用，恰好有软件刚启动，不把它列为候选
        let key = combo();
        let app = process(10, 98, r"C:\Tools\snip\snip.exe");
        let owners = Tracker::new().observe(&observation(100, &[key], vec![app]));
        assert_eq!(owners[&key], Owner::default());
    }

    #[test]
    fn 先释放后退出也能认定() {
        // 场景：软件先放开组合，几秒后才退出，仍认定是它；隔得太久的退出不算
        let key = combo();
        let app = process(10, 50, r"C:\Tools\snip\snip.exe");
        for (exit_at, count) in [(112, 1), (140, 0)] {
            let mut tracker = Tracker::new();
            tracker.observe(&observation(100, &[key], vec![app.clone()]));
            tracker.observe(&observation(110, &[], vec![app.clone()]));
            let owners = tracker.observe(&observation(exit_at, &[], vec![]));
            assert_eq!(owners[&key].candidates.len(), count);
            assert_eq!(owners[&key].certain, count == 1);
        }
    }

    #[test]
    fn 排除到只剩一个仍是可能() {
        // 场景：两个软件先后启动后组合被占用，其中一个退出而组合仍被占用，剩下的仍标可能，因为占用者也许是更早打开的软件
        let key = combo();
        let a = process(10, 98, r"C:\Tools\a\a.exe");
        let b = process(20, 99, r"C:\Tools\b\b.exe");
        let mut tracker = Tracker::new();
        tracker.observe(&observation(90, &[], vec![]));
        tracker.observe(&observation(100, &[key], vec![a, b.clone()]));
        let owners = tracker.observe(&observation(110, &[key], vec![b]));
        assert_eq!(owners[&key].candidates, vec![r"C:\Tools\b\b.exe"]);
        assert!(!owners[&key].certain);
    }

    #[test]
    fn 损坏的记录会忽略并重新开始() {
        // 场景：根目录的 hotkeys.json 内容损坏，读取时作空记录，不影响后续保存和推断
        let tmp = tempfile::tempdir().unwrap();
        let home = Home::new(tmp.path());
        std::fs::write(tmp.path().join("hotkeys.json"), "{坏").unwrap();
        let saved = load(&home);
        assert!(saved.is_empty());
        let key = combo();
        let program = r"C:\Tools\snip\snip.exe";
        let mut tracker = Tracker::with_saved(saved);
        tracker.observe(&observation(100, &[key], vec![process(10, 50, program)]));
        let owners = tracker.observe(&observation(110, &[], vec![]));
        save(&home, &owners).unwrap();
        assert_eq!(load(&home).get(&key).unwrap().candidates, vec![program]);
    }
}
