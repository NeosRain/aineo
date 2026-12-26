use super::{Autostart, Candidate, Home, Host, Path, Result, invalid};
use crate::{launch, registry::io_error};
use std::process::Command;
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

pub struct SystemHost;
const RUN: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";

pub(crate) fn utility(name: &str) -> Result<Command> {
    let root = std::env::var_os("SystemRoot")
        .ok_or_else(|| invalid(Path::new(name), "找不到 Windows 系统目录"))?;
    let mut cmd = Command::new(Path::new(&root).join("System32").join(name));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    Ok(cmd)
}

pub(crate) fn execute(cmd: &mut Command) -> Result<String> {
    let path = Path::new(cmd.get_program()).to_owned();
    let out = cmd.output().map_err(io_error(&path))?;
    if !out.status.success() {
        return Err(invalid(
            &path,
            format!(
                "系统命令执行失败（{}）：{}",
                out.status,
                crate::oem::decode(&out.stderr).trim()
            ),
        ));
    }
    Ok(crate::oem::decode(&out.stdout).trim().to_owned())
}

// 用任务计划程序和注册表的类型化属性查询，避免依赖本地化的命令输出。
// 名称只经环境变量传递，不拼进脚本。
fn query(name: &str, script: &str) -> Result<bool> {
    let result = execute(
        utility("WindowsPowerShell/v1.0/powershell.exe")?
            .env("AINEO_QUERY_NAME", name)
            .args(["-NoProfile", "-NonInteractive", "-Command", script]),
    )?;
    match result.as_str() {
        "True" => Ok(true),
        "False" => Ok(false),
        _ => Err(invalid(Path::new(name), "无法读取自启状态")),
    }
}

// Windows 命令行中，结束引号和内嵌引号前的反斜杠必须成倍转义。
pub(super) fn command_line(exe: &Path, args: &[String]) -> String {
    let mut cmd = format!("\"{}\"", exe.display());
    for arg in args {
        cmd.push_str(" \"");
        let mut slashes = 0;
        for ch in arg.chars() {
            if ch == '\\' {
                slashes += 1;
                continue;
            }
            cmd.extend(std::iter::repeat_n(
                '\\',
                if ch == '"' { slashes * 2 + 1 } else { slashes },
            ));
            cmd.push(ch);
            slashes = 0;
        }
        cmd.extend(std::iter::repeat_n('\\', slashes * 2));
        cmd.push('"');
    }
    cmd
}

fn candidates(exe: &Path) -> Result<Vec<Candidate>> {
    let mut system = System::new().map_err(|e| invalid(exe, format!("无法查询进程：{e}")))?;
    system.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().with_exe(UpdateKind::OnlyIfNotSet),
    );
    let normalize = |path: &Path| {
        dunce::simplified(path)
            .to_string_lossy()
            .replace('\\', "/")
            .to_lowercase()
    };
    let target = normalize(exe);
    let name = exe
        .file_name()
        .ok_or_else(|| invalid(exe, "缺少进程名"))?
        .to_string_lossy()
        .to_lowercase();
    let matches = |p: &sysinfo::Process| match p.exe() {
        Some(path) if !path.as_os_str().is_empty() => normalize(path) == target,
        _ => p.name().to_string_lossy().to_lowercase() == name,
    };
    let pids: Vec<_> = system
        .processes()
        .values()
        .filter(|p| matches(p))
        .map(sysinfo::Process::pid)
        .collect();
    if pids.is_empty() {
        return Ok(Vec::new());
    }
    // 只读候选的命令行和工作目录，刷新后再核对一次程序路径。
    system.refresh_processes_specifics(
        ProcessesToUpdate::Some(&pids),
        true,
        ProcessRefreshKind::nothing()
            .with_exe(UpdateKind::Always)
            .with_cmd(UpdateKind::Always)
            .with_cwd(UpdateKind::Always),
    );
    Ok(pids
        .into_iter()
        .filter_map(|pid| system.process(pid))
        .filter(|p| matches(p))
        .map(|p| Candidate {
            pid: p.pid().as_u32(),
            started_at: p.start_time(),
            has_exe: p.exe().is_some_and(Path::is_absolute),
            args: p.cmd().get(1..).map(<[_]>::to_vec),
            cwd: p
                .cwd()
                .filter(|path| path.is_absolute())
                .map(Path::to_owned),
        })
        .collect())
}

pub(super) fn started_at(pid: u32) -> Result<Option<u64>> {
    let mut system =
        System::new().map_err(|e| invalid(Path::new("run.json"), format!("无法查询进程：{e}")))?;
    let pid = sysinfo::Pid::from_u32(pid);
    system.refresh_processes(ProcessesToUpdate::Some(&[pid]), true);
    Ok(system.process(pid).map(sysinfo::Process::start_time))
}

impl Host for SystemHost {
    fn processes(&self, exe: &Path) -> Result<Vec<Candidate>> {
        candidates(exe)
    }

    #[cfg(windows)]
    fn kill_tree(&self, pid: u32) -> Result<()> {
        execute(utility("taskkill.exe")?.args(["/T", "/F", "/PID", &pid.to_string()]))?;
        Ok(())
    }

    #[cfg(not(windows))]
    fn kill_tree(&self, pid: u32) -> Result<()> {
        let mut system = System::new()
            .map_err(|e| invalid(Path::new("run.json"), format!("无法查询进程：{e}")))?;
        let pid = sysinfo::Pid::from_u32(pid);
        system.refresh_processes(ProcessesToUpdate::Some(&[pid]), true);
        if system.process(pid).is_some_and(sysinfo::Process::kill) {
            Ok(())
        } else {
            Err(invalid(
                Path::new("run.json"),
                format!("无法结束进程 {pid}"),
            ))
        }
    }

    fn kill(&self, pid: u32) -> Result<()> {
        execute(utility("taskkill.exe")?.args(["/F", "/PID", &pid.to_string()]))?;
        Ok(())
    }
    fn can_change_task(&self, name: &str) -> Result<bool> {
        query(
            name,
            r#"
$ErrorActionPreference='Stop'
$path = '\' + $env:AINEO_QUERY_NAME.TrimStart('\')
$tasks = @(Get-ScheduledTask -TaskName ([System.Management.Automation.WildcardPattern]::Escape([IO.Path]::GetFileName($path))) |
    Where-Object { ($_.TaskPath + $_.TaskName) -eq $path })
if ($tasks.Count -ne 1 -or $null -eq $tasks[0].Principal.RunLevel) { throw "无法读取计划任务权限 $path" }
$user = [Security.Principal.WindowsPrincipal]::new([Security.Principal.WindowsIdentity]::GetCurrent())
$level = [string]$tasks[0].Principal.RunLevel
if ($level -notin @('Highest','Limited','0','1')) { throw "计划任务权限未知 $path" }
($level -in @('Limited','0') -or $user.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator))
"#,
        )
    }
    fn enabled(&self, source: &Autostart) -> Result<bool> {
        match source {
            Autostart::Aineo(id) => Err(invalid(Path::new(id), "接管的自启由软件文件夹管理")),
            Autostart::Schtask(name) => query(
                name,
                r#"$ErrorActionPreference='Stop'; $s=New-Object -ComObject Schedule.Service; $s.Connect(); $s.GetFolder('\').GetTask($env:AINEO_QUERY_NAME).Enabled"#,
            ),
            Autostart::RunKey(name) => query(
                name,
                r#"$ErrorActionPreference='Stop'; $k=[Microsoft.Win32.Registry]::CurrentUser.OpenSubKey('Software\Microsoft\Windows\CurrentVersion\Run'); ($null -ne $k -and $k.GetValueNames() -contains $env:AINEO_QUERY_NAME)"#,
            ),
        }
    }
    fn enable(&self, source: &Autostart, on: bool, command: &str) -> Result<()> {
        match source {
            Autostart::Aineo(id) => {
                return Err(invalid(Path::new(id), "接管的自启由软件文件夹管理"));
            }
            Autostart::Schtask(name) => execute(utility("schtasks.exe")?.args([
                "/Change",
                "/TN",
                name,
                if on { "/ENABLE" } else { "/DISABLE" },
            ]))?,
            Autostart::RunKey(name) if on => execute(
                utility("reg.exe")?
                    .args(["add", RUN, "/v", name, "/t", "REG_SZ", "/d", command, "/f"]),
            )?,
            Autostart::RunKey(name) => {
                execute(utility("reg.exe")?.args(["delete", RUN, "/v", name, "/f"]))?
            }
        };
        Ok(())
    }
    fn task(&self, name: &str, run: bool) -> Result<()> {
        execute(utility("schtasks.exe")?.args([if run { "/Run" } else { "/End" }, "/TN", name]))?;
        Ok(())
    }
    fn launch_direct(&self, home: &Home, app: &crate::registry::App) -> Result<Option<u32>> {
        match launch::direct(home, app, launch::Mode::Detached)? {
            launch::Launched::Detached { pid } => Ok(Some(pid)),
            launch::Launched::Exited { .. } => unreachable!("后台启动只返回进程编号"),
        }
    }
    fn launch(&self, home: &Home, id: &str) -> Result<()> {
        launch::launch(home, id, launch::Mode::Detached)?;
        Ok(())
    }
}
