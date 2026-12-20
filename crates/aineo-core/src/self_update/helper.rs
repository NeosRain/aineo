use std::{
    fs::{self, File},
    io::{self, Write},
    path::Path,
    process::{Child, Command, Stdio},
    time::SystemTime,
};

const SCRIPT: &str = concat!(
    "\u{feff}param([string]$Dir, [string]$Source, [switch]$Relaunch)\n",
    "function Install-Aineo {\n",
    include_str!("../../../../install.ps1"),
    "\n}\n",
    include_str!("helper.ps1"),
);

// 本地来源仅供集成测试使用，不从环境变量或用户偏好读取。
pub(super) fn spawn(
    dir: &Path,
    cache: &Path,
    relaunch: bool,
    source: Option<&Path>,
) -> io::Result<Child> {
    let system = std::env::var_os("SystemRoot")
        .ok_or_else(|| io::Error::other("找不到 Windows 系统目录"))?;
    let shell = Path::new(&system).join("System32/WindowsPowerShell/v1.0/powershell.exe");
    let nonce = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_err(io::Error::other)?
        .as_nanos();
    let script = cache.join(format!("self-update-{}-{nonce}.ps1", std::process::id()));
    let mut file = File::create_new(&script)?;
    let start = || {
        file.write_all(SCRIPT.as_bytes())?;
        drop(file);
        let mut cmd = Command::new(shell);
        cmd.env_remove("PSModulePath")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-ExecutionPolicy",
                "Bypass",
                "-File",
            ])
            .arg(&script)
            .arg("-Dir")
            .arg(dir)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        if let Some(source) = source {
            cmd.arg("-Source").arg(source);
        }
        if relaunch {
            cmd.arg("-Relaunch");
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x08000000;
            const CREATE_NEW_PROCESS_GROUP: u32 = 0x00000200;
            cmd.creation_flags(CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP);
        }
        cmd.spawn()
    };
    start().map_err(|e| match fs::remove_file(&script) {
        Ok(()) => e,
        Err(cleanup) => {
            io::Error::other(format!("{e}；清理「{}」失败：{cleanup}", script.display()))
        }
    })
}
