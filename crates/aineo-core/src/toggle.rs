//! 组合开关按固定顺序执行，各部分分别报告状态。
pub(crate) mod system;
use crate::{
    activity,
    home::Home,
    manifest::{Autostart, Control, Toggle},
    registry::{self, App, Result, invalid},
    settings,
};
use std::path::{Path, PathBuf};
pub use system::SystemHost;

pub trait Host {
    fn processes(&self, exe: &Path) -> Result<Vec<u32>>;
    fn kill(&self, pid: u32) -> Result<()>;
    /// 只按完整路径匹配。返回 PID 和启动时间，无法提供时间时为 0。
    fn external_process(&self, exe: &Path) -> Result<Option<(u32, u64)>> {
        Ok(self.processes(exe)?.into_iter().next().map(|pid| (pid, 0)))
    }
    fn kill_tree(&self, pid: u32) -> Result<()> {
        self.kill(pid)
    }
    fn enabled(&self, source: &Autostart) -> Result<bool>;
    fn enable(&self, source: &Autostart, on: bool, command: &str) -> Result<()>;
    fn task(&self, name: &str, run: bool) -> Result<()>;
    fn launch(&self, home: &Home, id: &str) -> Result<()>;
}

#[derive(Debug, serde::Serialize)]
pub struct Part {
    pub control: Control,
    pub on: Option<bool>,
    pub error: Option<String>,
}
#[derive(Debug, serde::Serialize)]
pub struct ToggleView {
    pub id: String,
    pub label: String,
    pub help: Option<String>,
    pub controls: Vec<Control>,
    pub state: &'static str,
    pub parts: Vec<Part>,
}

fn program(app: &App, process: Option<&str>) -> Result<PathBuf> {
    let run = &app.manifest.run;
    let cwd = app.dir.join(&run.cwd);
    let name = settings::expand(&app.dir, process.unwrap_or(&run.program))?;
    let path = cwd.join(&name);
    if !path.try_exists().map_err(registry::io_error(&path))?
        && let Ok(exe) = which::which_in(&name, std::env::var_os("PATH"), &cwd)
    {
        return Ok(exe);
    }
    Ok(path)
}

pub(crate) fn running(app: &App, host: &dyn Host) -> Result<bool> {
    for t in &app.manifest.toggle {
        if t.controls.contains(&Control::Process)
            && !host
                .processes(&program(app, t.process.as_deref())?)?
                .is_empty()
        {
            return Ok(true);
        }
    }
    Ok(false)
}
fn status(app: &App, host: &dyn Host, t: &Toggle, control: Control) -> Result<Option<bool>> {
    match control {
        Control::Process => Ok(Some(
            !host
                .processes(&program(app, t.process.as_deref())?)?
                .is_empty(),
        )),
        Control::Autostart => host.enabled(t.autostart.as_ref().unwrap()).map(Some),
        Control::Setting => settings::boolean(app, t.setting.as_ref().unwrap()),
    }
}
pub(crate) fn view(app: &App, host: &dyn Host, t: &Toggle) -> ToggleView {
    let parts: Vec<_> = t
        .controls
        .iter()
        .map(|&control| {
            let (on, error) = match status(app, host, t, control) {
                Ok(Some(b)) => (Some(b), None),
                Ok(None) => (None, Some("布尔设置项缺失或值无效".into())),
                Err(e) => (None, Some(e.to_string())),
            };
            Part { control, on, error }
        })
        .collect();
    let state = if parts.iter().all(|p| p.on == Some(true)) {
        "on"
    } else if parts.iter().all(|p| p.on == Some(false)) {
        "off"
    } else {
        "mixed"
    };
    ToggleView {
        id: t.id.clone(),
        label: t.label.clone(),
        help: t.help.clone(),
        controls: t.controls.clone(),
        state,
        parts,
    }
}

fn process(home: &Home, host: &dyn Host, app: &App, t: &Toggle, on: bool) -> Result<()> {
    let exe = program(app, t.process.as_deref())?;
    let pids = host.processes(&exe)?;
    let task = match &t.autostart {
        Some(Autostart::Schtask(task)) => Some(task),
        _ => None,
    };
    if on {
        if !pids.is_empty() {
            return Ok(());
        }
        return match task {
            Some(name) => host.task(name, true),
            None => host.launch(home, &app.manifest.id),
        };
    }
    for pid in pids {
        if let Err(error) = host.kill(pid) {
            let reason = if let Some(name) = task {
                match host.task(name, false) {
                    Ok(()) => return Ok(()),
                    Err(e) => format!("{error}；结束计划任务「{name}」失败：{e}"),
                }
            } else {
                error.to_string()
            };
            return Err(invalid(&exe, format!("需要管理员权限：{reason}")));
        }
    }
    Ok(())
}
pub fn set(home: &Home, host: &dyn Host, id: &str, key: &str, on: bool) -> Result<ToggleView> {
    use Control::*;
    activity::tracked(home, id, "set_toggle", key, || {
        let app = registry::info(home, id)?;
        let t = app
            .manifest
            .toggle
            .iter()
            .find(|t| t.id == key)
            .ok_or_else(|| invalid(&app.dir, format!("没有开关「{key}」")))?;
        let order = if on {
            [Autostart, Process, Setting]
        } else {
            [Process, Autostart, Setting]
        };
        for control in order {
            if !t.controls.contains(&control) {
                continue;
            }
            if control == Process {
                process(home, host, &app, t, on)?;
                continue;
            }
            if status(&app, host, t, control)? == Some(on) {
                continue;
            }
            match control {
                Autostart => {
                    let source = t.autostart.as_ref().unwrap();
                    let command = if on && matches!(source, crate::manifest::Autostart::RunKey(_)) {
                        system::command_line(&program(&app, None)?, &app.manifest.run.args)
                    } else {
                        String::new()
                    };
                    host.enable(source, on, &command)?;
                }
                Setting => {
                    settings::edit(home, host, &app, t.setting.as_ref().unwrap(), on.into())?;
                }
                Process => unreachable!(),
            }
        }
        Ok(view(&app, host, t))
    })
}
#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::{backup, fixtures::*, settings};
    use std::cell::Cell;
    pub const PROCESS: &str = r#"
[[toggle]]
id="power"
label="运行"
controls=["process"]
"#;
    fn combo() -> String {
        PROCESS.replace(
            "[\"process\"]",
            "[\"process\",\"autostart\"]\nautostart={schtask=\"demo\"}",
        )
    }
    pub struct Fake {
        exe: Option<PathBuf>,
        running: Cell<bool>,
        enabled: Cell<bool>,
        denied: bool,
        pub run: std::cell::RefCell<Option<(String, String)>>,
    }
    impl Fake {
        pub fn new(on: bool, denied: bool) -> Self {
            Self {
                exe: None,
                running: Cell::new(on),
                enabled: Cell::new(on),
                denied,
                run: Default::default(),
            }
        }
        pub fn running_at(exe: PathBuf) -> Self {
            Self {
                exe: Some(exe),
                ..Self::new(true, false)
            }
        }
    }
    impl Host for Fake {
        fn processes(&self, exe: &Path) -> Result<Vec<u32>> {
            let matches = self.exe.as_deref().is_none_or(|target| target == exe);
            Ok(if self.running.get() && matches {
                vec![42]
            } else {
                vec![]
            })
        }
        fn kill(&self, _: u32) -> Result<()> {
            if self.denied {
                return Err(invalid(Path::new("demo"), "拒绝访问"));
            }
            self.running.set(false);
            Ok(())
        }
        fn enabled(&self, _: &Autostart) -> Result<bool> {
            Ok(self.enabled.get())
        }
        fn enable(&self, source: &Autostart, on: bool, command: &str) -> Result<()> {
            if let Autostart::RunKey(name) = source {
                if self.denied {
                    return Err(invalid(Path::new(name), "拒绝访问"));
                }
                self.run.replace(on.then(|| (name.clone(), command.into())));
            }
            self.enabled.set(on);
            Ok(())
        }
        fn task(&self, _: &str, run: bool) -> Result<()> {
            assert!(self.enabled.get());
            self.running.set(run);
            Ok(())
        }
        fn launch(&self, _: &Home, _: &str) -> Result<()> {
            panic!("不应直接启动")
        }
    }
    #[test]
    fn 进程和自启不同步时显示混合状态() {
        // 场景：进程已开但自启关闭，列出各自状态
        let (_tmp, h, _) = app(&combo());
        let host = Fake::new(true, false);
        host.enabled.set(false);
        let view = settings::describe_with_host(&h, &host, "demo").unwrap();
        let t = &view.toggles[0];
        assert_eq!(t.state, "mixed");
        assert_eq!(t.parts[0].on, Some(true));
        assert_eq!(t.parts[1].on, Some(false));
    }
    #[test]
    fn 关开关时结束进程并停用计划任务() {
        // 场景：进程和自启已开，关闭后均关闭
        let (_tmp, h, _) = app(&combo());
        let host = Fake::new(true, false);
        assert_eq!(set(&h, &host, "demo", "power", false).unwrap().state, "off");
        assert!(!host.running.get() && !host.enabled.get());
    }
    #[test]
    fn 开开关时启用并运行计划任务() {
        // 场景：自启停用，先启用再运行计划任务
        let (_tmp, h, _) = app(&combo());
        let host = Fake::new(false, false);
        assert_eq!(set(&h, &host, "demo", "power", true).unwrap().state, "on");
        assert!(host.running.get() && host.enabled.get());
    }
    #[test]
    fn 结束进程被拒时改结束计划任务() {
        // 场景：结束进程被拒绝，改用计划任务结束
        let (_tmp, h, _) = app(&combo());
        let host = Fake::new(true, true);
        assert_eq!(set(&h, &host, "demo", "power", false).unwrap().state, "off");
        assert!(!host.running.get() && !host.enabled.get());
    }
    #[test]
    fn 无计划任务时提示需要管理员权限() {
        // 场景：结束进程被拒绝，没有任务，提示权限不足
        let (_tmp, h, _) = app(PROCESS);
        assert!(
            set(&h, &Fake::new(true, true), "demo", "power", false)
                .unwrap_err()
                .to_string()
                .contains("需要管理员权限")
        );
    }
    #[test]
    fn 配置项开关读写布尔设置() {
        // 场景：开关跟随布尔设置变化，关闭开关会备份并写回
        let (_tmp, h, _) = app(BOOL);
        settings::set(&h, "demo", "visible", true.into()).unwrap();
        assert_eq!(
            settings::describe(&h, "demo").unwrap().toggles[0].state,
            "on"
        );
        let view = set(&h, &Fake::new(false, false), "demo", "show", false).unwrap();
        assert_eq!(view.state, "off");
        assert_eq!(backup::list(&h, "demo", "data").unwrap().len(), 1);
        assert_eq!(
            settings::describe(&h, "demo").unwrap().configs[0].settings[0].value,
            false
        );
        assert_eq!(crate::activity::recent(&h, 10).unwrap().len(), 2);
    }
}
