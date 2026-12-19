use crate::{
    home::Home,
    manifest::Run,
    registry::{self, Error, checked_child, invalid, io_error},
};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File},
    io::{self, Write},
    path::Path,
    process::{Command, Stdio},
    time::SystemTime,
};
use sysinfo::{Pid, Process, ProcessesToUpdate, System};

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
    Running { pid: u32, started_at: u64 },
    Stopped,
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
    check_file(&path)?;
    let file = File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(&path)
        .map_err(io_error(&path))?;
    file.try_lock().map_err(|e| match e {
        fs::TryLockError::WouldBlock => invalid(&path, "软件正在前台运行或正在处理启动、停止操作"),
        fs::TryLockError::Error(error) => io_error(&path)(error),
    })?;
    Ok(file)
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

pub(crate) fn command(id: &str, dir: &Path, run: &Run) -> Result<Command> {
    let cwd = dir.join(&run.cwd);
    let meta = cwd
        .metadata()
        .map_err(|e| invalid(&cwd, format!("软件「{id}」无法访问工作目录：{e}")))?;
    if !meta.is_dir() {
        return Err(invalid(&cwd, format!("软件「{id}」的工作目录不是文件夹")));
    }
    let local = cwd.join(&run.program);
    let program = if local
        .try_exists()
        .map_err(|e| invalid(&local, format!("软件「{id}」无法访问入口：{e}")))?
    {
        local
    } else {
        which::which_in(&run.program, std::env::var_os("PATH"), &cwd).map_err(|e| {
            invalid(
                &local,
                format!("软件「{id}」找不到入口程序「{}」：{e}", run.program),
            )
        })?
    };
    let mut command = Command::new(&program);
    command.current_dir(&cwd).args(&run.args);
    Ok(command)
}

pub fn launch(home: &Home, id: &str, mode: Mode) -> Result<Launched> {
    let app = registry::info(home, id)?;
    let logs = app.dir.join("logs");
    if let Err(error) = fs::create_dir(&logs)
        && error.kind() != io::ErrorKind::AlreadyExists
    {
        return Err(io_error(&logs)(error));
    }
    checked_child(&logs)?;
    let _lock = lock(&logs)?;
    let path = logs.join("run.json");
    if let RunState::Running { pid, .. } = read_state(&path)? {
        return Err(invalid(
            &path,
            format!("软件「{id}」已经在运行（pid {pid}）"),
        ));
    }
    let run = app.manifest.run;
    let mut command = command(id, &app.dir, &run)?;
    let program = Path::new(command.get_program()).to_owned();
    let launch_error = |e| invalid(&program, format!("软件「{id}」启动失败：{e}"));
    if let Mode::Wait = mode {
        let status = command.status().map_err(launch_error)?;
        return Ok(Launched::Exited {
            code: status.code().unwrap_or(1),
        });
    }

    let log = rotate(&logs)?;
    command
        .stdin(Stdio::null())
        .stderr(log.try_clone().map_err(io_error(&logs))?)
        .stdout(log);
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
        program: run.program,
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

fn with_process<T>(
    path: &Path,
    action: impl FnOnce(&Record, &Process) -> Result<T>,
) -> Result<Option<T>> {
    if !check_file(path)? {
        return Ok(None);
    }
    let record: Record = serde_json::from_slice(&fs::read(path).map_err(io_error(path))?)
        .map_err(|e| invalid(path, format!("运行记录格式错误：{e}")))?;
    let mut system = System::new().map_err(|e| invalid(path, format!("无法查询进程：{e}")))?;
    let pid = Pid::from_u32(record.pid);
    system.refresh_processes(ProcessesToUpdate::Some(&[pid]), true);
    if let Some(process) = system.process(pid)
        && record.pid > 0
        && process.start_time() > 0
        && process.start_time().abs_diff(record.started_at) <= 5
    {
        return action(&record, process).map(Some);
    }
    fs::remove_file(path).map_err(io_error(path))?;
    Ok(None)
}

fn read_state(path: &Path) -> Result<RunState> {
    Ok(with_process(path, |record, _| {
        Ok(RunState::Running {
            pid: record.pid,
            started_at: record.started_at,
        })
    })?
    .unwrap_or(RunState::Stopped))
}

/// 只跟踪后台进程。查询出错时输出诊断并返回 Stopped，批量查询可用 try_status 收集错误。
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
    let logs = registry::info(home, id)?.dir.join("logs");
    let path = logs.join("run.json");
    if checked_child(&logs)?.is_none() || !check_file(&path)? {
        return Ok(RunState::Stopped);
    }
    let _lock = lock(&logs)?;
    read_state(&path)
}

pub fn stop(home: &Home, id: &str) -> Result<()> {
    let logs = registry::info(home, id)?.dir.join("logs");
    let path = logs.join("run.json");
    let stopped = || invalid(&path, format!("软件「{id}」没有在运行"));
    if checked_child(&logs)?.is_none() || !check_file(&path)? {
        return Err(stopped());
    }
    let _lock = lock(&logs)?;
    with_process(&path, |_, process| terminate(id, &path, process))?.ok_or_else(stopped)?;
    fs::remove_file(&path).map_err(io_error(&path))
}

fn terminate(id: &str, path: &Path, process: &Process) -> Result<()> {
    #[cfg(windows)]
    {
        let root = std::env::var_os("SystemRoot")
            .ok_or_else(|| invalid(path, "找不到 Windows 系统目录"))?;
        let output = Command::new(Path::new(&root).join("System32/taskkill.exe"))
            .args(["/T", "/F", "/PID", &process.pid().to_string()])
            .output()
            .map_err(io_error(path))?;
        if !output.status.success() {
            return Err(invalid(
                path,
                format!(
                    "停止软件「{id}」失败：taskkill {} {}",
                    output.status,
                    String::from_utf8_lossy(&output.stderr)
                ),
            ));
        }
    }
    #[cfg(not(windows))]
    if !process.kill() {
        return Err(invalid(path, format!("停止软件「{id}」失败")));
    }
    Ok(())
}
