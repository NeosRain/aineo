//! 真实的全局快捷键探测、进程表读取和桌面后台监控线程。
use super::{
    Combo, Probe,
    owner::{self, Observation, Process, Tracker},
    scan_combos,
};
use crate::home::Home;
use std::collections::BTreeSet;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

pub(crate) struct SystemProbe;

impl Probe for SystemProbe {
    fn occupied(&self, combos: &[Combo]) -> std::result::Result<BTreeSet<Combo>, String> {
        let raw: Vec<(u32, u8)> = combos
            .iter()
            .map(|combo| (combo.win32_modifiers(), combo.vk()))
            .collect();
        let hits = aineo_handles::hotkey::occupied(&raw)
            .map_err(|e| format!("试注册全局快捷键失败：{e}"))?;
        let mut result = BTreeSet::new();
        for (modifiers, vk) in hits {
            if let Some(combo) = Combo::from_win32(modifiers, vk) {
                result.insert(combo);
            }
        }
        Ok(result)
    }

    fn processes(&self) -> std::result::Result<Vec<Process>, String> {
        let mut system = System::new().map_err(|e| format!("无法查询进程表：{e}"))?;
        system.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing().with_exe(UpdateKind::Always),
        );
        let mut processes = Vec::new();
        for process in system.processes().values() {
            if process.pid().as_u32() == std::process::id() {
                continue; // aineo 自己不注册全局快捷键
            }
            let program = match process.exe() {
                Some(exe) if exe.is_absolute() => exe.to_string_lossy().into_owned(),
                _ => process.name().to_string_lossy().into_owned(),
            };
            if program.is_empty() {
                continue;
            }
            processes.push(Process {
                pid: process.pid().as_u32(),
                started_at: process.start_time(),
                program,
            });
        }
        Ok(processes)
    }
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_secs())
}

pub(crate) fn watch(home: Home) {
    if let Err(error) = thread::Builder::new()
        .name("hotkeys-owner".into())
        .spawn(move || run(home))
    {
        eprintln!("启动快捷键占用后台监控失败：{error}");
    }
}

fn run(home: Home) {
    let probe = SystemProbe;
    let mut saved = owner::load(&home);
    let mut tracker = Tracker::with_saved(saved.clone());
    let mut previous: Option<std::collections::BTreeMap<String, u64>> = None;
    let mut last_scan = 0u64;
    let mut scan_until = 0u64;
    let mut first = true;
    loop {
        let current = unix_now();
        let processes = match probe.processes() {
            Ok(processes) => processes,
            Err(error) => {
                eprintln!("快捷键占用监控读取进程表失败：{error}");
                thread::sleep(Duration::from_secs(2));
                continue;
            }
        };
        let signature = owner::signature(&processes);
        let changed = previous.as_ref().is_some_and(|old| *old != signature);
        if changed {
            scan_until = current.saturating_add(10);
        }
        previous = Some(signature);
        let due =
            first || changed || current <= scan_until || current.saturating_sub(last_scan) >= 30;
        if due {
            let combos = scan_combos();
            match probe.occupied(&combos) {
                Ok(occupied) => {
                    let observation = Observation {
                        now: current,
                        occupied,
                        processes,
                    };
                    let owners = tracker.observe(&observation);
                    if owners != saved {
                        match owner::save(&home, &owners) {
                            Ok(()) => saved = owners,
                            Err(error) => eprintln!("保存快捷键占用记录失败：{error}"),
                        }
                    }
                    last_scan = current;
                    first = false;
                }
                Err(error) => {
                    eprintln!("快捷键占用扫描失败：{error}");
                    last_scan = current;
                    first = false;
                }
            }
        }
        thread::sleep(Duration::from_secs(2));
    }
}
