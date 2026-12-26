pub(crate) mod handoff;
pub(crate) mod matching;

use crate::{
    home::Home,
    manifest::Run,
    registry::{self, App, Error, checked_child, invalid, io_error},
    toggle::{Host, SystemHost},
};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::SystemTime,
};
#[cfg(test)]
use sysinfo::{Pid, ProcessesToUpdate, System};

type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Default, Clone, Copy)]
pub enum Mode {
    #[default]
    Detached,
    Wait,
}

#[derive(Debug)]
pub enum Launched {
    Detached { pid: u32 },
    Exited { code: i32 },
}

#[derive(Debug, PartialEq, Eq)]
pub enum RunState {
    Running {
        pid: u32,
        started_at: u64,
        external: bool,
    },
    Stopped,
}

impl RunState {
    pub fn is_running(&self) -> bool {
        matches!(self, Self::Running { .. })
    }

    pub fn is_external(&self) -> bool {
        matches!(self, Self::Running { external: true, .. })
    }
}

#[derive(Serialize, Deserialize)]
struct Record {
    pid: u32,
    started_at: u64,
    program: String,
}

fn check_file(path: &Path) -> Result<bool> {
    match checked_child(path)? {
        Some(meta) if !meta.is_file() => Err(invalid(path, "必须是普通文件")),
        meta => Ok(meta.is_some()),
    }
}

// 跨 CLI 进程保护检查、启动和记录更新。前台运行期间持锁但不写 run.json。
fn lock(logs: &Path) -> Result<File> {
    let path = logs.join("launch.lock");
    let file = lock_file(&path)?;
    file.try_lock().map_err(|e| match e {
        fs::TryLockError::WouldBlock => invalid(&path, "软件正在前台运行或正在处理启动、停止操作"),
        fs::TryLockError::Error(error) => io_error(&path)(error),
    })?;
    Ok(file)
}

fn lock_file(path: &Path) -> Result<File> {
    check_file(path)?;
    File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)
        .map_err(io_error(path))
}

fn rotate(logs: &Path) -> Result<File> {
    let latest = logs.join("latest.log");
    if check_file(&latest)? {
        let previous = logs.join("previous.log");
        check_file(&previous)?;
        fs::rename(&latest, &previous).map_err(io_error(&previous))?;
    }
    File::create_new(&latest).map_err(io_error(&latest))
}

// 原地登记的 cwd 是绝对路径，拷贝登记的 cwd 相对于软件文件夹。
pub(crate) fn find_program(id: &str, cwd: &Path, run: &Run) -> Result<Option<PathBuf>> {
    let local = cwd.join(&run.program);
    if local
        .try_exists()
        .map_err(|e| invalid(&local, format!("软件「{id}」无法访问入口：{e}")))?
    {
        return Ok(Some(local));
    }
    match which::which_in(&run.program, std::env::var_os("PATH"), cwd) {
        Ok(exe) => Ok(Some(exe)),
        Err(which::Error::CannotFindBinaryPath) => Ok(None),
        Err(e) => Err(invalid(
            &local,
            format!("软件「{id}」找不到入口程序「{}」：{e}", run.program),
        )),
    }
}

pub(crate) fn command(id: &str, dir: &Path, run: &Run) -> Result<Command> {
    let cwd = dir.join(&run.cwd);
    let meta = cwd
        .metadata()
        .map_err(|e| invalid(&cwd, format!("软件「{id}」无法访问工作目录：{e}")))?;
    if !meta.is_dir() {
        return Err(invalid(&cwd, format!("软件「{id}」的工作目录不是文件夹")));
    }
    let program = find_program(id, &cwd, run)?.ok_or_else(|| {
        invalid(
            &cwd.join(&run.program),
            format!("软件「{id}」找不到入口程序「{}」", run.program),
        )
    })?;
    let mut command = Command::new(&program);
    command.current_dir(&cwd).args(&run.args);
    Ok(command)
}

pub fn launch(home: &Home, id: &str, mode: Mode) -> Result<Launched> {
    match mode {
        Mode::Wait => direct(home, &registry::info(home, id)?, mode),
        Mode::Detached => launch_with_host(home, &SystemHost, id),
    }
}

/// 后台启动，任务和本地执行都要将实际启动的进程编号交给调用方。
pub fn launch_with_host(home: &Home, host: &dyn Host, id: &str) -> Result<Launched> {
    let app = registry::info(home, id)?;
    let pid = match handoff::send(&app, host, handoff::Action::Start, None)? {
        Some(outcome) => outcome.pid,
        None => host.launch_direct(home, &app)?,
    }
    .ok_or_else(|| invalid(&app.dir, format!("软件「{id}」未返回启动进程编号")))?;
    Ok(Launched::Detached { pid })
}

fn logs_dir(app: &App) -> Result<PathBuf> {
    let logs = app.dir.join("logs");
    if let Err(error) = fs::create_dir(&logs)
        && error.kind() != io::ErrorKind::AlreadyExists
    {
        return Err(io_error(&logs)(error));
    }
    checked_child(&logs)?;
    Ok(logs)
}

pub(crate) fn direct(home: &Home, app: &App, mode: Mode) -> Result<Launched> {
    let id = &app.manifest.id;
    let _migration = crate::migrate::if_present(&app.dir)?;
    let logs = logs_dir(app)?;
    let _lock = lock(&logs)?;
    let path = logs.join("run.json");
    if let RunState::Running { pid, .. } = read_state(&path, &SystemHost)? {
        return Err(invalid(
            &path,
            format!("软件「{id}」已经在运行（pid {pid}）"),
        ));
    }
    let mut command = command(id, &app.dir, &app.manifest.run)?;
    let vars = crate::api::launch_env(home, crate::api::secrets(home).as_ref(), &app.manifest)?;
    let injected = !vars.is_empty();
    command.envs(vars);
    if app.manifest.tray {
        command.env("AINEO_TRAY", "1");
    }
    let program = Path::new(command.get_program()).to_owned();
    let launch_error = |e| invalid(&program, format!("软件「{id}」启动失败：{e}"));
    if let Mode::Wait = mode {
        let status = command.status().map_err(launch_error)?;
        return Ok(Launched::Exited {
            code: status.code().unwrap_or(1),
        });
    }

    let mut log = rotate(&logs)?;
    command.stdin(Stdio::null());
    if injected {
        // 后台进程可长于启动方的生命周期，不能依赖启动方持续过滤其输出。
        writeln!(log, "已注入 API 凭据，为防止泄漏，本次不记录软件输出。")
            .map_err(io_error(&logs.join("latest.log")))?;
        command.stdout(Stdio::null()).stderr(Stdio::null());
    } else {
        command
            .stderr(log.try_clone().map_err(io_error(&logs))?)
            .stdout(log);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
        command.creation_flags(CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP);
    }
    let started_at = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_err(|e| invalid(&path, format!("无法获取启动时间：{e}")))?
        .as_secs();
    let mut child = command.spawn().map_err(launch_error)?;
    let pid = child.id();
    let record = Record {
        pid,
        started_at,
        program: app.manifest.run.program.clone(),
    };
    if let Err(error) = write_record(&path, &record) {
        if let Err(cleanup) = child.kill().and_then(|_| child.wait()) {
            return Err(invalid(
                &path,
                format!("{error}；清理进程 {pid} 失败：{cleanup}"),
            ));
        }
        return Err(error);
    }
    #[cfg(unix)]
    std::thread::spawn(move || {
        if let Err(error) = child.wait() {
            eprintln!("回收进程 {pid} 失败：{error}");
        }
    });
    Ok(Launched::Detached { pid })
}

fn write_record(path: &Path, record: &Record) -> Result<()> {
    let data =
        serde_json::to_vec(record).map_err(|e| invalid(path, format!("无法生成运行记录：{e}")))?;
    let mut file = File::create_new(path).map_err(io_error(path))?;
    if let Err(error) = file.write_all(&data) {
        fs::remove_file(path).map_err(io_error(path))?;
        return Err(io_error(path)(error));
    }
    Ok(())
}

impl Record {
    fn matches(&self, pid: u32, started_at: u64) -> bool {
        self.pid == pid && pid > 0 && started_at > 0 && started_at.abs_diff(self.started_at) <= 5
    }
}

fn read_record(path: &Path) -> Result<Option<Record>> {
    if !check_file(path)? {
        return Ok(None);
    }
    serde_json::from_slice(&fs::read(path).map_err(io_error(path))?)
        .map(Some)
        .map_err(|e| invalid(path, format!("运行记录格式错误：{e}")))
}

fn read_state(path: &Path, host: &dyn Host) -> Result<RunState> {
    let Some(record) = read_record(path)? else {
        return Ok(RunState::Stopped);
    };
    if host
        .started_at(record.pid)
        .map_err(|e| invalid(path, format!("无法核对运行记录：{e}")))?
        .is_some_and(|time| record.matches(record.pid, time))
    {
        return Ok(RunState::Running {
            pid: record.pid,
            started_at: record.started_at,
            external: false,
        });
    }
    fs::remove_file(path).map_err(io_error(path))?;
    Ok(RunState::Stopped)
}

/// 优先使用有效的后台记录。查询出错时输出诊断并返回 Stopped，批量查询可用 try_status 收集错误。
pub fn status(home: &Home, id: &str) -> RunState {
    match try_status(home, id) {
        Ok(state) => state,
        Err(error) => {
            eprintln!("无法查询软件「{id}」的运行状态：{error}");
            RunState::Stopped
        }
    }
}

pub fn try_status(home: &Home, id: &str) -> Result<RunState> {
    try_status_with_host(home, &SystemHost, id)
}

pub fn try_status_with_host(home: &Home, host: &dyn Host, id: &str) -> Result<RunState> {
    let app = registry::info(home, id)?;
    let logs = app.dir.join("logs");
    let path = logs.join("run.json");
    if checked_child(&logs)?.is_some() && check_file(&path)? {
        let _lock = lock(&logs)?;
        let state = read_state(&path, host)?;
        if state != RunState::Stopped {
            return Ok(state);
        }
    }
    Ok(match external_process(&app, host)? {
        Some((_, pid, started_at)) => RunState::Running {
            pid,
            started_at,
            external: true,
        },
        None => RunState::Stopped,
    })
}

pub(crate) fn entry_path(app: &App) -> Result<PathBuf> {
    let run = &app.manifest.run;
    let cwd = app.dir.join(&run.cwd);
    match find_program(&app.manifest.id, &cwd, run)? {
        Some(path) => registry::canonicalize(&path).map_err(io_error(&path)),
        None => Ok(cwd.join(&run.program)),
    }
}

pub(crate) fn external_process(app: &App, host: &dyn Host) -> Result<Option<(PathBuf, u32, u64)>> {
    let run = &app.manifest.run;
    let cwd = app.dir.join(&run.cwd);
    if !cwd.try_exists().map_err(io_error(&cwd))? {
        return Ok(None);
    }
    let exe = entry_path(app)?;
    #[cfg(windows)]
    {
        let root = std::env::var_os("SystemRoot")
            .ok_or_else(|| invalid(&exe, "找不到 Windows 系统目录"))?;
        let root = registry::canonicalize(&root).map_err(io_error(Path::new(&root)))?;
        if exe
            .ancestors()
            .any(|p| p.as_os_str().eq_ignore_ascii_case(root.as_os_str()))
        {
            return Ok(None);
        }
    }
    let found = matching::processes(app, host, &exe, &run.args, false)?;
    Ok(found
        .into_iter()
        .min_by_key(|p| (p.started_at, p.pid))
        .map(|p| (exe, p.pid, p.started_at)))
}

pub fn stop(home: &Home, id: &str) -> Result<()> {
    stop_with_host(home, &SystemHost, id)
}

pub fn stop_with_host(home: &Home, host: &dyn Host, id: &str) -> Result<()> {
    let app = registry::info(home, id)?;
    if handoff::send(&app, host, handoff::Action::Stop, None)?.is_some() {
        return Ok(());
    }
    stop_direct(&app, host, false)
}

fn stop_direct(app: &App, host: &dyn Host, in_task: bool) -> Result<()> {
    let id = &app.manifest.id;
    let logs = app.dir.join("logs");
    let path = logs.join("run.json");
    let stopped = || invalid(&path, format!("软件「{id}」没有在运行"));
    let _lock = if checked_child(&logs)?.is_some() {
        let guard = lock(&logs)?;
        if let RunState::Running { pid, .. } = read_state(&path, host)? {
            // 管理员任务不能仅凭普通权限可写的运行记录结束进程。
            if in_task {
                let exe = entry_path(app)?;
                if !matching::processes(app, host, &exe, &app.manifest.run.args, false)?
                    .iter()
                    .any(|candidate| candidate.pid == pid)
                {
                    return Err(invalid(
                        &path,
                        format!("软件「{id}」的运行记录与入口不符，取消停止"),
                    ));
                }
            }
            terminate(host, id, &path, pid)?;
            return fs::remove_file(&path).map_err(io_error(&path));
        }
        Some(guard)
    } else {
        None
    };
    let (exe, pid, _) = external_process(app, host)?.ok_or_else(stopped)?;
    terminate(host, id, &exe, pid)
}

fn terminate(host: &dyn Host, id: &str, exe: &Path, pid: u32) -> Result<()> {
    host.kill_tree(pid).map_err(|error| {
        invalid(
            exe,
            format!("需要管理员权限：停止软件「{id}」失败：{error}"),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        fixtures::*,
        toggle::tests::{Fake, bundled_program, candidate, interpreter},
    };

    #[test]
    fn 停止接管的管理员软件不关自启() {
        // 场景：登录任务已启动管理员软件，普通权限点停止，只停这一次（issue #018）
        let m = crate::toggle::task_host::Machine::new();
        m.login().unwrap();
        stop_with_host(&m.home, &m, "demo").unwrap();
        assert!(!m.running.get() && m.enabled());
        assert!(!m.dir.join("logs/run.json").exists());
    }

    #[test]
    fn 任务侧停止时重新核对入口参数() {
        // 场景：运行记录的编号和时间都匹配，但任务读到其他模块的参数，不能停止（issue #018）
        let m = crate::toggle::task_host::Machine::new();
        m.login().unwrap();
        m.manifest(&["-m", "other"], "");
        assert!(stop_with_host(&m.home, &m, "demo").is_err());
        assert!(m.running.get() && m.enabled());
    }

    #[test]
    fn 停止有记录的进程被拒提示需要管理员() {
        // 场景：未接管的后台进程权限变高，停止被拒时提示管理员权限并保留系统错误和记录（issue #018）
        let m = crate::toggle::task_host::Machine::new();
        fs::remove_file(m.dir.join("autostart.json")).unwrap();
        fs::write(m.dir.join("aineo.toml"), BASE).unwrap();
        m.launch(&m.home, "demo").unwrap();
        m.elevated.set(true);
        let error = stop_with_host(&m.home, &m, "demo").unwrap_err().to_string();
        assert!(
            error.contains("需要管理员权限") && error.contains("普通权限拒绝访问"),
            "{error}"
        );
        assert!(m.running.get() && m.dir.join("logs/run.json").exists());
    }

    #[test]
    fn 自带解释器不认别的脚本和模块() {
        // 场景：自带解释器只跑别的脚本、别的模块、无参数或命令行不可读，查询和停止都判未运行（issue #016）
        let (_tmp, h, cwd, host) =
            bundled_program(".venv/Scripts/python.exe", &["-m", "tools.a"], "");
        fs::write(cwd.join("other.py"), []).unwrap();
        let mut unknown = candidate(4, &cwd, &[]);
        unknown.args = None;
        host.candidates.replace(vec![
            candidate(1, &cwd, &["other.py"]),
            candidate(2, &cwd, &["-m", "tools.ab"]),
            candidate(3, &cwd, &[]),
            unknown,
        ]);
        let state = try_status_with_host(&h, &host, "demo").unwrap();
        let result = stop_with_host(&h, &host, "demo");
        assert_eq!(host.pids(), [1, 2, 3, 4]);
        assert_eq!(state, RunState::Stopped);
        assert!(result.unwrap_err().to_string().contains("没有在运行"));
    }

    #[test]
    fn 自带解释器认得自己的模块() {
        // 场景：其他模块更早启动，自己的模块可带额外参数，查询和停止都只认自己的模块（issue #016）
        for args in [&["-m", "tools.a"][..], &["-m", "tools.a", "--quiet"]] {
            let (_tmp, h, cwd, host) =
                bundled_program(".venv/Scripts/python.exe", &["-m", "tools.a"], "");
            host.candidates.replace(vec![
                candidate(1, &cwd, &["-m", "tools.b"]),
                candidate(2, &cwd, args),
            ]);
            assert_eq!(
                try_status_with_host(&h, &host, "demo").unwrap(),
                RunState::Running {
                    pid: 2,
                    started_at: 2,
                    external: true
                }
            );
            stop_with_host(&h, &host, "demo").unwrap();
            assert_eq!(host.pids(), [1]);
        }
    }

    #[test]
    fn 清单只写选项的自带程序照旧只看程序() {
        // 场景：自带程序只写选项，带其他选项自启、双击文件或读不到命令行都算运行中（issue #016）
        for option in [
            "--minimized",
            #[cfg(windows)]
            "/minimized",
        ] {
            let (_tmp, h, cwd, host) = bundled_program("demo.exe", &[option], "");
            fs::write(cwd.join("note.txt"), []).unwrap();
            let mut unknown = candidate(3, &cwd, &[]);
            unknown.args = None;
            for process in [
                candidate(1, &cwd, &["--autostart"]),
                candidate(2, &cwd, &["note.txt"]),
                unknown,
            ] {
                host.candidates.replace(vec![process]);
                assert!(
                    try_status_with_host(&h, &host, "demo")
                        .unwrap()
                        .is_external()
                );
            }
        }
    }

    #[test]
    fn 同一解释器跑别的脚本不算运行中() {
        // 场景：只有别的脚本运行，查询和停止均判未运行，保留其他进程（issue #014）
        let (_tmp, h, cwd, host) = interpreter(&["main.cmd"], "");
        host.candidates
            .replace(vec![candidate(1, &cwd, &["other.cmd"])]);
        assert_eq!(
            try_status_with_host(&h, &host, "demo").unwrap(),
            RunState::Stopped
        );
        assert!(
            stop_with_host(&h, &host, "demo")
                .unwrap_err()
                .to_string()
                .contains("没有在运行")
        );
        assert_eq!(host.pids(), [1]);
    }

    #[test]
    fn 共用解释器时只停止自己的脚本() {
        // 场景：其他脚本和参数不同的实例更早启动，停止时只选匹配中最早的进程（issue #014）
        let (_tmp, h, cwd, host) = interpreter(&["main.cmd", "work"], "");
        host.candidates.replace(vec![
            candidate(1, &cwd, &["other.cmd", "work"]),
            candidate(2, &cwd, &["main.cmd", "home"]),
            candidate(4, &cwd, &["main.cmd", "work"]),
            candidate(3, &cwd, &["main.cmd", "work"]),
        ]);
        assert_eq!(
            try_status_with_host(&h, &host, "demo").unwrap(),
            RunState::Running {
                pid: 3,
                started_at: 3,
                external: true
            }
        );
        stop_with_host(&h, &host, "demo").unwrap();
        assert_eq!(host.pids(), [1, 2, 4]);
    }

    #[test]
    fn 同一脚本的不同写法仍能识别() {
        // 场景：相对路径按各自工作目录解析，脚本前的解释器选项和额外尾参不影响识别（issue #014）
        let (_tmp, h, cwd, host) = interpreter(&["./main.cmd", "work"], "");
        let script = if cfg!(windows) {
            r"APP\MAIN.cmd"
        } else {
            "app/main.cmd"
        };
        host.candidates.replace(vec![candidate(
            1,
            cwd.parent().unwrap(),
            &["-X", "utf8", script, "work", "--extra"],
        )]);
        assert!(
            try_status_with_host(&h, &host, "demo")
                .unwrap()
                .is_external()
        );
    }

    #[test]
    fn 读不到命令行时判为未运行() {
        // 场景：没有命令行、相对脚本缺工作目录或只有进程名时均不能确认身份（issue #014）
        let (_tmp, h, cwd, host) = interpreter(&["main.cmd"], "");
        let mut unknown = candidate(1, &cwd, &[]);
        unknown.args = None;
        let mut relative = candidate(2, &cwd, &["main.cmd"]);
        relative.cwd = None;
        let mut name_only = candidate(3, &cwd, &["main.cmd"]);
        name_only.has_exe = false;
        host.candidates.replace(vec![unknown, relative, name_only]);
        assert_eq!(
            try_status_with_host(&h, &host, "demo").unwrap(),
            RunState::Stopped
        );
        let mut absolute = candidate(4, &cwd, &[cwd.join("main.cmd").to_str().unwrap()]);
        absolute.cwd = None;
        host.candidates.replace(vec![absolute]);
        assert!(
            try_status_with_host(&h, &host, "demo")
                .unwrap()
                .is_external()
        );
    }

    #[test]
    fn 脚本作为别人的参数不算运行中() {
        // 场景：另一个脚本将本软件脚本当参数打开，不算本软件在运行（issue #014）
        let (_tmp, h, cwd, host) = interpreter(&["main.cmd"], "");
        host.candidates
            .replace(vec![candidate(1, &cwd, &["other.cmd", "main.cmd"])]);
        assert_eq!(
            try_status_with_host(&h, &host, "demo").unwrap(),
            RunState::Stopped
        );
    }

    #[cfg(windows)]
    #[test]
    fn 别人的进程核对不了时不影响本软件() {
        // 场景：同一解释器的其他进程带着访问不了的路径，本软件状态照常给出，也不把它认成自己（issue #014）
        let (_tmp, h, cwd, host) = interpreter(&["main.cmd"], "");
        host.candidates
            .replace(vec![candidate(1, &cwd, &["nul", "main.cmd"])]);
        assert_eq!(
            try_status_with_host(&h, &host, "demo").unwrap(),
            RunState::Stopped
        );
        host.candidates
            .borrow_mut()
            .push(candidate(2, &cwd, &["main.cmd"]));
        assert!(matches!(
            try_status_with_host(&h, &host, "demo").unwrap(),
            RunState::Running { pid: 2, .. }
        ));
    }

    #[test]
    fn 自带程序不带参数启动仍算运行中() {
        // 场景：自带程序配置了最小化选项，双击启动不带参数仍识别（issue #014）
        let (_tmp, h, dir) = app("");
        let cwd = dir.join("app");
        fs::write(cwd.join("demo.exe"), []).unwrap();
        fs::write(
            dir.join("aineo.toml"),
            BASE.replace("[run]", "[run]\nargs=['--minimized']"),
        )
        .unwrap();
        let host = Fake::running_at(registry::canonicalize(cwd.join("demo.exe")).unwrap());
        host.candidates.replace(vec![candidate(1, &cwd, &[])]);
        assert!(
            try_status_with_host(&h, &host, "demo")
                .unwrap()
                .is_external()
        );
    }

    #[test]
    fn 按模块启动时核对模块名() {
        // 场景：外部解释器使用 -m 启动，只匹配以同一模块参数开头的进程（issue #014）
        let (_tmp, h, cwd, host) = interpreter(&["-m", "demo"], "");
        host.candidates
            .replace(vec![candidate(1, &cwd, &["-m", "other"])]);
        assert_eq!(
            try_status_with_host(&h, &host, "demo").unwrap(),
            RunState::Stopped
        );
        host.candidates
            .replace(vec![candidate(2, &cwd, &["-m", "demo", "--extra"])]);
        assert!(
            try_status_with_host(&h, &host, "demo")
                .unwrap()
                .is_external()
        );
    }

    #[cfg(windows)]
    #[test]
    fn 真实进程按脚本区分() {
        // 场景：临时解释器运行两个脚本，停止 main.cmd 后 other.cmd 仍在运行（issue #014）
        use std::os::windows::process::CommandExt;
        struct Child(std::process::Child);
        impl Drop for Child {
            fn drop(&mut self) {
                // 关闭输入让 set /p 退出，失败断言同样回收子进程。
                drop(self.0.stdin.take());
                if let Err(e) = self.0.wait() {
                    eprintln!("回收测试进程失败：{e}");
                }
            }
        }
        let (tmp, h, cwd, _) = interpreter(&["/D", "/C", "main.cmd"], "");
        let exe = tmp.path().join("shared.exe");
        let root = std::env::var_os("SystemRoot").unwrap();
        fs::copy(Path::new(&root).join("System32/cmd.exe"), &exe).unwrap();
        let start = |script: &str| {
            use std::io::{BufRead, BufReader};
            fs::write(cwd.join(script), b"@echo ready\r\n@set /p input=wait\r\n").unwrap();
            let mut child = Child(
                Command::new(&exe)
                    .current_dir(&cwd)
                    .args(["/D", "/C", script])
                    .creation_flags(0x08000000)
                    .stdin(Stdio::piped())
                    .stdout(Stdio::piped())
                    .spawn()
                    .unwrap(),
            );
            let mut ready = String::new();
            BufReader::new(child.0.stdout.as_mut().unwrap())
                .read_line(&mut ready)
                .unwrap();
            assert_eq!(ready.trim_end(), "ready");
            child
        };
        let mut other = start("other.cmd");
        assert_eq!(
            try_status_with_host(&h, &SystemHost, "demo").unwrap(),
            RunState::Stopped
        );
        let mut main = start("main.cmd");
        assert!(
            matches!(try_status_with_host(&h, &SystemHost, "demo").unwrap(),
            RunState::Running {pid, external:true, ..} if pid == main.0.id())
        );
        stop_with_host(&h, &SystemHost, "demo").unwrap();
        assert!(main.0.try_wait().unwrap().is_some());
        assert!(other.0.try_wait().unwrap().is_none());
    }

    #[test]
    fn 外部启动的进程算运行中() {
        // 场景：原地和拷贝登记都按入口绝对路径匹配外部进程（issue #004）
        for copy in [false, true] {
            let tmp = tempfile::tempdir().unwrap();
            let home = Home::new(tmp.path().join("home"));
            let src = tmp.path().join("demo");
            fs::create_dir(&src).unwrap();
            fs::write(src.join("demo.exe"), []).unwrap();
            let app = registry::register(
                &home,
                &src,
                registry::RegisterOptions {
                    copy,
                    ..Default::default()
                },
            )
            .unwrap();
            let cwd = if copy {
                app.dir.join("app")
            } else {
                registry::canonicalize(src).unwrap()
            };
            let host = Fake::running_at(cwd.join("demo.exe"));
            assert!(matches!(
                try_status_with_host(&home, &host, "demo").unwrap(),
                RunState::Running {
                    pid: 42,
                    external: true,
                    ..
                }
            ));
            assert!(!app.dir.join("logs").exists());
        }
    }

    #[test]
    fn aineo启动的进程不算外部() {
        // 场景：无进程时未运行，有有效运行记录时优先识别为 aineo 启动（issue #004）
        let (_tmp, home, dir) = app("");
        assert_eq!(
            try_status_with_host(&home, &Fake::new(false, false), "demo").unwrap(),
            RunState::Stopped
        );
        let pid = Pid::from_u32(std::process::id());
        let mut system = System::new().unwrap();
        system.refresh_processes(ProcessesToUpdate::Some(&[pid]), true);
        let started_at = system.process(pid).unwrap().start_time();
        fs::create_dir(dir.join("logs")).unwrap();
        fs::write(
            dir.join("logs/run.json"),
            serde_json::json!({
                "pid":pid.as_u32(), "started_at":started_at, "program":"demo.exe"
            })
            .to_string(),
        )
        .unwrap();
        assert!(matches!(
            try_status_with_host(&home, &Fake::new(true, false), "demo").unwrap(),
            RunState::Running {
                external: false,
                ..
            }
        ));
    }

    #[cfg(windows)]
    #[test]
    fn 系统通用程序不做外部匹配() {
        // 场景：入口位于系统目录，不能显示运行中或停止系统进程（issue #004）
        let (_tmp, home, dir) = app("");
        let root = std::env::var("SystemRoot").unwrap().replace('\\', "/");
        for program in [format!("{root}/explorer.exe"), "cmd.exe".into()] {
            fs::write(dir.join("aineo.toml"), BASE.replace("demo.exe", &program)).unwrap();
            let host = Fake::new(true, false);
            assert_eq!(
                try_status_with_host(&home, &host, "demo").unwrap(),
                RunState::Stopped
            );
            assert!(
                stop_with_host(&home, &host, "demo")
                    .unwrap_err()
                    .to_string()
                    .contains("没有在运行")
            );
        }
    }

    #[test]
    fn 停止外部进程() {
        // 场景：没有运行记录，停止外部进程后状态为未运行（issue #004）
        let (_tmp, home, _) = app("");
        let host = Fake::new(true, false);
        stop_with_host(&home, &host, "demo").unwrap();
        assert_eq!(
            try_status_with_host(&home, &host, "demo").unwrap(),
            RunState::Stopped
        );
    }

    #[test]
    fn 停止外部进程被拒提示需要管理员() {
        // 场景：外部进程拒绝停止，提示管理员权限并保留错误原因（issue #004）
        let (_tmp, home, _) = app("");
        let error = stop_with_host(&home, &Fake::new(true, true), "demo")
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("需要管理员权限：")
                && error.contains("demo.exe")
                && error.contains("拒绝访问"),
            "{error}"
        );
    }
}
