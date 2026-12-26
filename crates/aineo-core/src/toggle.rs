//! 组合开关按固定顺序执行，各部分分别报告状态。
pub(crate) mod system;
#[cfg(test)]
pub(crate) mod task_host;
use crate::{
    activity,
    home::Home,
    launch::{handoff, matching},
    manifest::{Autostart, Control, Toggle},
    migrate,
    registry::{self, App, Result, invalid},
    settings,
};
use std::path::{Path, PathBuf};
pub use system::SystemHost;

#[derive(Clone, Default)]
pub struct Candidate {
    pub pid: u32,
    pub started_at: u64,
    /// 不含程序名。None 表示无法读取命令行。
    pub args: Option<Vec<std::ffi::OsString>>,
    pub cwd: Option<PathBuf>,
    pub has_exe: bool,
}

pub trait Host {
    /// 按程序路径列出候选。仅名称一致但读不到路径时，标记 has_exe = false。
    fn processes(&self, exe: &Path) -> Result<Vec<Candidate>>;
    fn started_at(&self, pid: u32) -> Result<Option<u64>> {
        system::started_at(pid)
    }
    fn kill(&self, pid: u32) -> Result<()>;
    fn kill_tree(&self, pid: u32) -> Result<()> {
        self.kill(pid)
    }
    fn can_change_task(&self, name: &str) -> Result<bool>;
    fn enabled(&self, source: &Autostart) -> Result<bool>;
    fn enable(&self, source: &Autostart, on: bool, command: &str) -> Result<()>;
    fn task(&self, name: &str, run: bool) -> Result<()>;
    fn launch(&self, home: &Home, id: &str) -> Result<()>;
    /// 已在执行端，不能再次交给计划任务。旧 Host 的开关只需要知道是否成功。
    fn launch_direct(&self, home: &Home, app: &App) -> Result<Option<u32>> {
        self.launch(home, &app.manifest.id).map(|()| None)
    }
}

#[derive(Debug, serde::Serialize)]
pub struct Part {
    pub control: Control,
    pub on: Option<bool>,
    pub error: Option<String>,
}
#[derive(Debug, serde::Serialize)]
pub struct ToggleView {
    pub group: Option<String>,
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

pub(crate) fn process_spec(app: &App, t: &Toggle) -> Result<(PathBuf, Vec<String>)> {
    let resolve = |process| -> Result<PathBuf> {
        let path = program(app, process)?;
        if path.try_exists().map_err(registry::io_error(&path))? {
            registry::canonicalize(&path).map_err(registry::io_error(&path))
        } else {
            Ok(path)
        }
    };
    let exe = resolve(t.process.as_deref())?;
    let args = if let Some(args) = &t.process_args {
        args.iter()
            .map(|a| settings::expand(&app.dir, a))
            .collect::<Result<Vec<_>>>()?
    } else if t.process.is_none() || matching::same_path(&exe, &resolve(None)?) {
        app.manifest.run.args.clone()
    } else {
        vec![]
    };
    Ok((exe, args))
}

fn process_target(app: &App, host: &dyn Host, t: &Toggle) -> Result<(PathBuf, Vec<Candidate>)> {
    let (exe, args) = process_spec(app, t)?;
    let found = matching::processes(app, host, &exe, &args, true)?;
    Ok((exe, found))
}

pub(crate) fn running(app: &App, host: &dyn Host) -> Result<bool> {
    for t in &app.manifest.toggle {
        if t.controls.contains(&Control::Process) && !process_target(app, host, t)?.1.is_empty() {
            return Ok(true);
        }
    }
    Ok(false)
}
fn status(app: &App, host: &dyn Host, t: &Toggle, control: Control) -> Result<Option<bool>> {
    match control {
        Control::Process => Ok(Some(!process_target(app, host, t)?.1.is_empty())),
        Control::Autostart => {
            let source = t.autostart.as_ref().unwrap();
            if migrate::managed(app, source)? {
                let name = format!(r"\aineo\{}", app.manifest.id);
                if !host
                    .enabled(&Autostart::Schtask(name.clone()))
                    .map_err(|e| invalid(&app.dir, format!("无法确认计划任务「{name}」：{e}")))?
                {
                    return Err(invalid(
                        &app.dir,
                        format!("计划任务「{name}」不存在或已停用"),
                    ));
                }
                migrate::enabled(app).map(Some)
            } else {
                host.enabled(source).map(Some)
            }
        }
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
        group: t.group.clone(),
        controls: t.controls.clone(),
        state,
        parts,
    }
}

fn process(home: &Home, host: &dyn Host, app: &App, t: &Toggle, on: bool) -> Result<()> {
    let action = if on {
        handoff::Action::Start
    } else {
        handoff::Action::Stop
    };
    if handoff::send(app, host, action, Some(&t.id))?.is_some() {
        return Ok(());
    }
    process_direct(home, host, app, t, on, false)
}

pub(crate) fn process_direct(
    home: &Home,
    host: &dyn Host,
    app: &App,
    t: &Toggle,
    on: bool,
    in_task: bool,
) -> Result<()> {
    let (exe, args) = process_spec(app, t)?;
    // 任务侧须重新核对完整路径，不沿用普通权限按进程名识别的退路。
    let candidates = matching::processes(app, host, &exe, &args, !in_task)?;
    let task = match &t.autostart {
        Some(source @ Autostart::Schtask(task)) if !in_task && !migrate::managed(app, source)? => {
            Some(task)
        }
        _ => None,
    };
    if on {
        if !candidates.is_empty() {
            return Ok(());
        }
        return match task {
            Some(name) => host.task(name, true),
            None => host.launch_direct(home, app).map(|_| ()),
        };
    }
    for candidate in candidates {
        if let Err(error) = host.kill(candidate.pid) {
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
pub fn autostart(home: &Home, id: &str) -> Result<()> {
    autostart_with(home, &SystemHost, id)
}
fn autostart_with(home: &Home, host: &dyn Host, id: &str) -> Result<()> {
    let app = registry::info(home, id)?;
    if handoff::receive(home, host, &app)? {
        return Ok(());
    }
    if migrate::enabled(&app)? {
        host.launch_direct(home, &app)?;
    }
    Ok(())
}

/// 本人主动接管唯一的计划任务开关。
pub fn takeover(home: &Home, id: &str) -> Result<()> {
    crate::migrate::takeover(home, id, None)
}
pub fn takeover_toggle(home: &Home, id: &str, key: &str) -> Result<()> {
    crate::migrate::takeover(home, id, Some(key))
}

pub fn set(home: &Home, host: &dyn Host, id: &str, key: &str, on: bool) -> Result<ToggleView> {
    use Control::*;
    activity::tracked(home, id, "set_toggle", key, || {
        // 先核对迁移锁，避免还原进行中先结束进程。启动、写标记时还会各自加锁。
        let mut app = registry::info(home, id)?;
        let guard = migrate::if_present(&app.dir)?;
        if guard.is_some() {
            app = registry::info(home, id)?;
        }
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
        let mut changes = Vec::new();
        for control in order {
            if !t.controls.contains(&control) || status(&app, host, t, control)? == Some(on) {
                continue;
            }
            changes.push(control);
        }
        if (changes.contains(&Autostart) || (on && changes.contains(&Process)))
            && let Some(source @ crate::manifest::Autostart::Schtask(name)) = &t.autostart
            && !migrate::managed(&app, source)?
            && !host.can_change_task(name)?
        {
            return Err(registry::Error::NeedsTakeover);
        }
        drop(guard);
        // 仅对确实变更的部分执行逆操作，设置项始终最后原子写入。
        let change = |control, on: bool| -> Result<()> {
            match control {
                Autostart => {
                    let source = t.autostart.as_ref().unwrap();
                    if migrate::managed(&app, source)? {
                        return migrate::set_enabled(&app, on);
                    }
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
                Process => process(home, host, &app, t, on)?,
            }
            Ok(())
        };
        for (index, &control) in changes.iter().enumerate() {
            if let Err(mut error) = change(control, on) {
                for &previous in changes[..index].iter().rev() {
                    if let Err(undo) = change(previous, !on) {
                        error =
                            invalid(&app.dir, format!("{error}；开关「{key}」回退失败：{undo}"));
                    }
                }
                return Err(error);
            }
        }
        Ok(view(&app, host, t))
    })
}
#[cfg(test)]
pub(crate) mod tests {
    use super::task_host::{Machine, Response};
    use super::*;
    use crate::{backup, fixtures::*, settings};
    use std::{
        cell::{Cell, RefCell},
        fs,
    };

    #[test]
    fn 接管的管理员软件能关闭开关() {
        // 场景：登录任务启动管理员软件后，普通权限关开关，同时停止进程和自启（issue #018）
        let m = Machine::new();
        m.login().unwrap();
        assert_eq!(m.switch(false).unwrap().state, "off");
        assert!(!m.running.get() && !m.enabled());
    }

    #[test]
    fn 接管的管理员软件由任务启动() {
        // 场景：管理员软件未运行时，打开开关和后台启动都由已有任务执行（issue #018）
        let m = Machine::new();
        m.record(true, false);
        assert_eq!(m.switch(true).unwrap().state, "on");
        assert!(m.elevated.get());
        m.switch(false).unwrap();
        let launched = crate::launch::launch_with_host(&m.home, &m, "demo").unwrap();
        assert!(matches!(
            launched,
            crate::launch::Launched::Detached { pid: 42 }
        ));
        assert!(m.running.get() && m.elevated.get() && !m.enabled());
    }

    #[test]
    fn 过期请求不影响开机自启() {
        // 场景：遗留了过期的停止请求，登录任务清掉请求后按原标记启动（issue #018）
        let m = Machine::new();
        let path = m.dir.join("logs/request.json");
        fs::write(&path, r#"{"id":17,"time":1,"action":"stop"}"#).unwrap();
        fs::write(m.dir.join("logs/result.json"), r#"{"id":17,"result":null}"#).unwrap();
        m.login().unwrap();
        assert!(m.running.get() && !path.exists());
        assert!(!m.dir.join("logs/result.json").exists());
    }

    #[test]
    fn 任务侧失败时开关保持原状() {
        // 场景：任务侧停止失败，普通权限收到原始错误且自启与进程保持开启（issue #018）
        let m = Machine::new();
        m.login().unwrap();
        m.response.set(Response::Denied);
        let error = m.switch(false).unwrap_err().to_string();
        assert!(error.contains("任务侧拒绝访问"), "{error}");
        assert_eq!(m.state(), "on");
        assert!(m.enabled());
    }

    #[test]
    fn 任务没有回应时报错并清理() {
        // 场景：触发失败或任务未回复，报中文错误并清理请求、结果，回退自启（issue #018）
        for (response, reason) in [
            (Response::Silent, "超时"),
            (Response::WrongId, "超时"),
            (Response::Failed, "无法触发"),
        ] {
            let m = Machine::new();
            m.record(true, false);
            m.response.set(response);
            let error = m.switch(true).unwrap_err().to_string();
            assert!(error.contains(reason) && error.contains("demo"), "{error}");
            assert!(!m.enabled() && !m.running.get());
            for file in fs::read_dir(m.dir.join("logs")).unwrap() {
                assert_eq!(file.unwrap().path().extension().unwrap(), "lock");
            }
        }
    }

    #[test]
    fn 同一软件并发启停不覆盖请求() {
        // 场景：开关正等待任务时再次停止，第二个请求报忙，首个请求和任务侧取锁不受影响（issue #018）
        let m = Machine::new();
        m.login().unwrap();
        m.response.set(Response::Concurrent);
        assert_eq!(m.switch(false).unwrap().state, "off");
        assert!(!m.dir.join("logs/request.json").exists());
        assert!(!m.dir.join("logs/result.json").exists());
    }

    #[test]
    fn 任务侧只停开关指定的进程() {
        // 场景：开关指向辅助进程，关闭后只有辅助进程停止（issue #018）
        let m = Machine::new();
        m.manifest(&[], "process='worker.exe'");
        m.login().unwrap();
        m.worker.set(true);
        assert_eq!(m.switch(false).unwrap().state, "off");
        assert!(m.running.get() && !m.worker.get());
    }

    #[test]
    fn 读不到命令行时按运行记录识别() {
        // 场景：普通权限读不到主程序路径和参数，仅有效且匹配的记录能识别并关闭（issue #018）
        let m = Machine::new();
        m.manifest(&["-m", "demo"], "process='demo.exe'");
        m.login().unwrap();
        m.run_record(43, 100);
        assert_eq!(m.state(), "mixed");
        m.run_record(42, 10);
        assert_eq!(m.state(), "mixed");
        m.run_record(42, 100);
        m.manifest(
            &["-m", "demo"],
            "process='demo.exe'\nprocess_args=['-m','worker']",
        );
        assert_eq!(m.state(), "mixed");
        m.manifest(&["-m", "demo"], "process='demo.exe'");
        assert_eq!(m.state(), "on");
        assert_eq!(m.switch(false).unwrap().state, "off");
        assert!(!m.running.get());
    }

    #[test]
    fn 普通软件启停不经过任务() {
        // 场景：没有接管记录或任务为普通权限，进程开关直接启停（issue #018）
        for managed in [false, true] {
            let m = Machine::new();
            if managed {
                m.record(false, false);
            } else {
                fs::remove_file(m.dir.join("autostart.json")).unwrap();
                fs::write(m.dir.join("aineo.toml"), format!("{BASE}{PROCESS}")).unwrap();
            }
            m.response.set(Response::Failed);
            assert_eq!(m.switch(true).unwrap().state, "on");
            assert!(!m.elevated.get());
            assert_eq!(m.switch(false).unwrap().state, "off");
            assert!(!m.running.get());
            crate::launch::launch_with_host(&m.home, &m, "demo").unwrap();
            crate::launch::stop_with_host(&m.home, &m, "demo").unwrap();
            assert!(!m.running.get());
        }
    }

    pub fn interpreter(args: &[&str], extra: &str) -> (tempfile::TempDir, Home, PathBuf, Fake) {
        let (tmp, home, dir) = app("");
        let cwd = dir.join("app");
        let exe = tmp.path().join("shared.exe");
        fs::write(&exe, []).unwrap();
        for name in ["main.cmd", "other.cmd"] {
            fs::write(cwd.join(name), []).unwrap();
        }
        let manifest = BASE.replace(
            "\"demo.exe\"",
            &format!(
                "{}\nargs={args:?}",
                toml::Value::String(exe.display().to_string())
            ),
        );
        fs::write(dir.join("aineo.toml"), format!("{manifest}{extra}")).unwrap();
        let host = Fake::running_at(registry::canonicalize(exe).unwrap());
        (tmp, home, cwd, host)
    }

    pub fn candidate(pid: u32, cwd: &Path, args: &[&str]) -> Candidate {
        Candidate {
            pid,
            started_at: pid.into(),
            args: Some(args.iter().map(Into::into).collect()),
            cwd: Some(cwd.into()),
            has_exe: true,
        }
    }

    pub fn bundled_program(
        program: &str,
        args: &[&str],
        extra: &str,
    ) -> (tempfile::TempDir, Home, PathBuf, Fake) {
        let (tmp, home, dir) = app("");
        let cwd = dir.join("app");
        let exe = cwd.join(program);
        fs::create_dir_all(exe.parent().unwrap()).unwrap();
        fs::write(&exe, []).unwrap();
        let manifest = BASE.replace("\"demo.exe\"", &format!("'{program}'\nargs={args:?}"));
        fs::write(dir.join("aineo.toml"), format!("{manifest}{extra}")).unwrap();
        let host = Fake::running_at(registry::canonicalize(exe).unwrap());
        (tmp, home, cwd, host)
    }

    #[test]
    fn 开关按模块识别自带解释器() {
        // 场景：自带解释器先运行其他模块，后台模块启动后开关才显示开，关闭只停后台模块（issue #016）
        let (_tmp, h, cwd, host) = bundled_program(
            "python.exe",
            &["-m", "tools.a"],
            &format!("{PROCESS}process='python.exe'\nprocess_args=['-m','tools.worker']"),
        );
        let state = || {
            settings::describe_with_host(&h, &host, "demo")
                .unwrap()
                .toggles[0]
                .state
        };
        host.candidates
            .replace(vec![candidate(1, &cwd, &["-m", "tools.a"])]);
        assert_eq!(state(), "off");
        host.candidates
            .borrow_mut()
            .push(candidate(2, &cwd, &["-m", "tools.worker"]));
        assert_eq!(state(), "on");
        assert_eq!(set(&h, &host, "demo", "power", false).unwrap().state, "off");
        assert_eq!(host.pids(), [1]);
    }

    #[test]
    fn 进程开关只认自己的脚本() {
        // 场景：共用解释器有其他脚本运行，默认和显式指定入口的开关只识别、停止本软件（issue #014）
        for explicit in [false, true] {
            let (tmp, h, cwd, host) = interpreter(&["main.cmd"], PROCESS);
            if explicit {
                let path = h.apps_dir().join("demo/aineo.toml");
                let text = fs::read_to_string(&path).unwrap();
                fs::write(
                    path,
                    format!(
                        "{text}process='{}'",
                        tmp.path().join("shared.exe").display()
                    ),
                )
                .unwrap();
            }
            host.candidates
                .replace(vec![candidate(1, &cwd, &["other.cmd"])]);
            assert_eq!(
                settings::describe_with_host(&h, &host, "demo")
                    .unwrap()
                    .toggles[0]
                    .state,
                "off"
            );
            host.candidates
                .borrow_mut()
                .push(candidate(2, &cwd, &["main.cmd"]));
            assert_eq!(
                settings::describe_with_host(&h, &host, "demo")
                    .unwrap()
                    .toggles[0]
                    .state,
                "on"
            );
            assert_eq!(set(&h, &host, "demo", "power", false).unwrap().state, "off");
            assert_eq!(host.pids(), [1]);
        }
    }

    #[test]
    fn 同一解释器的开关可指定另一个脚本() {
        // 场景：入口拉起后台服务后退出，开关用 process_args 指向服务脚本，只识别和停止服务（issue #014）
        let (tmp, h, cwd, host) = interpreter(&["main.cmd"], PROCESS);
        let path = h.apps_dir().join("demo/aineo.toml");
        let text = fs::read_to_string(&path).unwrap();
        fs::write(
            path,
            format!(
                "{text}process='{}'\nprocess_args=['other.cmd']",
                tmp.path().join("shared.exe").display()
            ),
        )
        .unwrap();
        let state = || {
            settings::describe_with_host(&h, &host, "demo")
                .unwrap()
                .toggles[0]
                .state
        };
        host.candidates
            .replace(vec![candidate(1, &cwd, &["main.cmd"])]);
        assert_eq!(state(), "off");
        host.candidates
            .borrow_mut()
            .push(candidate(2, &cwd, &["other.cmd", "--quiet"]));
        assert_eq!(state(), "on");
        assert_eq!(set(&h, &host, "demo", "power", false).unwrap().state, "off");
        assert_eq!(host.pids(), [1]);
    }

    #[test]
    fn 进程开关可声明参数() {
        // 场景：开关指定其他解释器时按展开后的参数识别，只写 process_args 则清单报错（issue #014）
        let (_tmp, h, cwd, host) = interpreter(
            &[],
            &format!("{PROCESS}process='{{dir}}/worker.exe'\nprocess_args=['{{app}}/main.cmd']"),
        );
        let exe = h.apps_dir().join("demo/worker.exe");
        fs::write(&exe, []).unwrap();
        let host = Fake {
            exe: Some(exe),
            ..host
        };
        host.candidates.replace(vec![
            candidate(1, &cwd, &["other.cmd"]),
            candidate(2, &cwd, &["main.cmd"]),
        ]);
        assert_eq!(set(&h, &host, "demo", "power", false).unwrap().state, "off");
        assert_eq!(host.pids(), [1]);
        for args in ["[]", "['main.cmd']"] {
            let (_tmp, h, _) = app(&format!("{PROCESS}process_args={args}"));
            let error = registry::info(&h, "demo").unwrap_err().to_string();
            assert!(
                error.contains("process_args") && error.contains("power"),
                "{error}"
            );
        }
    }

    #[test]
    fn 只有无参数开关能按进程名匹配() {
        // 场景：读不到完整程序路径，外部状态和带参开关不认，无参数开关保留按名称匹配（issue #014）
        for args in [vec![], vec!["main.cmd"]] {
            let (_tmp, h, cwd, host) = interpreter(&args, PROCESS);
            let mut process = candidate(1, &cwd, &["main.cmd"]);
            process.has_exe = false;
            host.candidates.replace(vec![process]);
            assert!(
                !crate::launch::try_status_with_host(&h, &host, "demo")
                    .unwrap()
                    .is_running()
            );
            let view = settings::describe_with_host(&h, &host, "demo").unwrap();
            assert_eq!(
                view.toggles[0].state,
                if args.is_empty() { "on" } else { "off" }
            );
            set(&h, &host, "demo", "power", false).unwrap();
            if args.is_empty() {
                assert!(host.pids().is_empty());
            } else {
                assert_eq!(host.pids(), [1]);
            }
        }
    }

    #[test]
    fn 最高权限任务先查后做() {
        // 场景：普通权限关闭最高权限任务，提示接管且未停止进程（issue #008）
        let (_tmp, h, _) = app(&combo());
        let host = Fake {
            highest: true,
            ..Fake::new(true, false)
        };
        assert!(matches!(
            set(&h, &host, "demo", "power", false),
            Err(registry::Error::NeedsTakeover)
        ));
        assert!(!host.stopped.get() && host.running.get() && host.enabled.get());
    }
    #[test]
    fn 中途失败回退() {
        // 场景：进程停止后计划任务修改失败，进程重新运行（issue #008）
        let (_tmp, h, _) = app(&combo());
        let host = Fake {
            fail_change: true,
            ..Fake::new(true, false)
        };
        assert!(set(&h, &host, "demo", "power", false).is_err());
        assert!(host.stopped.get() && host.running.get() && host.enabled.get());
    }
    #[test]
    fn 接管自启一次提权() {
        // 场景：一次授权替换任务并保存原 XML，拒绝则保留原状态（issue #008）
        crate::migrate::tests::check_takeover();
    }
    #[test]
    fn 接管后开关免提权() {
        // 场景：接管后只改 enabled 和进程，登录时按标记决定是否启动（issue #008）
        let (_tmp, h, dir) = app(&combo().replace("schtask", "aineo"));
        let path = dir.join("autostart.json");
        std::fs::write(&path, r#"{"enabled":true}"#).unwrap();
        let host = Fake {
            highest: true,
            fail_change: true,
            ..Fake::new(true, false)
        };
        assert_eq!(set(&h, &host, "demo", "power", false).unwrap().state, "off");
        let flag: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(flag["enabled"], false);
        assert!(!host.running.get());
        autostart_with(&h, &host, "demo").unwrap();
        assert!(!host.running.get());
        assert_eq!(set(&h, &host, "demo", "power", true).unwrap().state, "on");
        host.running.set(false);
        autostart_with(&h, &host, "demo").unwrap();
        assert!(host.running.get());
        host.enabled.set(false);
        assert!(
            settings::describe_with_host(&h, &host, "demo")
                .unwrap()
                .toggles[0]
                .parts[1]
                .error
                .is_some()
        );
    }
    #[test]
    fn 迁移锁占用时不先停止进程() {
        // 场景：自启记录正被还原，关闭开关应在停止进程前报错（issue #008）
        let (_tmp, h, dir) = app(&combo().replace("schtask", "aineo"));
        std::fs::write(dir.join("autostart.json"), r#"{"enabled":true}"#).unwrap();
        let host = Fake::new(true, false);
        let _guard = migrate::lock(&dir).unwrap();
        assert!(set(&h, &host, "demo", "power", false).is_err());
        assert!(!host.stopped.get());
    }
    #[test]
    fn 更新自启保留其他记录字段() {
        // 场景：开关只改 enabled，已有的自启备份信息原样保留（issue #008）
        let (_tmp, h, dir) = app(&combo().replace("schtask", "aineo"));
        let path = dir.join("autostart.json");
        std::fs::write(&path, r#"{"enabled":true,"extra":"保留"}"#).unwrap();
        set(&h, &Fake::new(true, false), "demo", "power", false).unwrap();
        let saved: serde_json::Value =
            serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        assert_eq!(saved, serde_json::json!({"enabled":false,"extra":"保留"}));
    }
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
        pub candidates: RefCell<Vec<Candidate>>,
        running: Cell<bool>,
        enabled: Cell<bool>,
        denied: bool,
        highest: bool,
        fail_change: bool,
        pub missing_task: bool,
        stopped: Cell<bool>,
        pub on_launch: Option<Box<dyn Fn()>>,
        pub run: RefCell<Option<(String, String)>>,
    }
    impl Fake {
        pub fn pids(&self) -> Vec<u32> {
            self.candidates.borrow().iter().map(|p| p.pid).collect()
        }
        pub fn new(on: bool, denied: bool) -> Self {
            Self {
                exe: None,
                candidates: Default::default(),
                running: Cell::new(on),
                enabled: Cell::new(on),
                denied,
                highest: false,
                fail_change: false,
                missing_task: false,
                stopped: Cell::new(false),
                on_launch: None,
                run: Default::default(),
            }
        }
        pub fn set_task_enabled(&self, enabled: bool) {
            self.enabled.set(enabled);
        }
        pub fn running_at(exe: PathBuf) -> Self {
            Self {
                exe: Some(exe),
                ..Self::new(true, false)
            }
        }
    }
    impl Host for Fake {
        fn processes(&self, exe: &Path) -> Result<Vec<Candidate>> {
            let matches = self.exe.as_deref().is_none_or(|target| target == exe);
            Ok(if self.running.get() && matches {
                if self.candidates.borrow().is_empty() {
                    vec![Candidate {
                        pid: 42,
                        has_exe: true,
                        ..Default::default()
                    }]
                } else {
                    self.candidates.borrow().clone()
                }
            } else {
                vec![]
            })
        }
        fn kill(&self, pid: u32) -> Result<()> {
            if self.denied {
                return Err(invalid(Path::new("demo"), "拒绝访问"));
            }
            self.stopped.set(true);
            self.candidates.borrow_mut().retain(|p| p.pid != pid);
            self.running.set(!self.candidates.borrow().is_empty());
            Ok(())
        }
        fn can_change_task(&self, _: &str) -> Result<bool> {
            Ok(!self.highest)
        }
        fn enabled(&self, source: &Autostart) -> Result<bool> {
            if self.missing_task
                && let Autostart::Schtask(name) = source
            {
                return Err(invalid(Path::new(name), "计划任务不存在\n所在位置 行:1"));
            }
            Ok(self.enabled.get())
        }
        fn enable(&self, source: &Autostart, on: bool, command: &str) -> Result<()> {
            if self.fail_change {
                return Err(invalid(Path::new("demo"), "修改失败"));
            }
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
            if let Some(start) = &self.on_launch {
                start();
            } else {
                assert!(self.highest, "外部计划任务不应直接启动程序");
            }
            self.running.set(true);
            Ok(())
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
