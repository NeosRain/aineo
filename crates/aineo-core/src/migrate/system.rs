use super::*;
use crate::toggle::system::{execute, utility};
use sha2::{Digest, Sha256};
use std::process::Command;

pub(super) struct Windows;
fn powershell(script: &str) -> Result<Command> {
    let mut cmd = utility("WindowsPowerShell/v1.0/powershell.exe")?;
    let prelude =
        "$ErrorActionPreference='Stop'; [Console]::OutputEncoding=[Text.UTF8Encoding]::new($false)";
    cmd.args(["-NoProfile", "-NonInteractive", "-Command"])
        .arg(format!("{prelude}\n{script}"));
    Ok(cmd)
}

impl Host for Windows {
    fn processes(&self) -> &dyn toggle::Host {
        &toggle::SystemHost
    }
    fn export(&self, name: &str, id: &str) -> Result<Task> {
        let script = r#"
$s=New-Object -ComObject Schedule.Service
$s.Connect()
$t=$s.GetFolder('\').GetTask($env:AINEO_TASK)
if ($t.Path -ne $env:AINEO_TASK -or $t.Definition.Principal.RunLevel -ne 1) {throw "不是指定的最高权限任务 $env:AINEO_TASK"}
@{xml=$t.Xml;enabled=$t.Enabled} | ConvertTo-Json -Compress
"#;
        let xml = execute(powershell(script)?.env("AINEO_TASK", name))?;
        #[derive(Deserialize)]
        struct Snapshot {
            xml: String,
            enabled: bool,
        }
        let snapshot: Snapshot = serde_json::from_str(&xml).map_err(|e| {
            invalid(
                Path::new(name),
                format!("软件「{id}」无法导出计划任务：{e}"),
            )
        })?;
        Ok(Task {
            old_name: name.into(),
            old_xml: snapshot.xml,
            new_name: format!(r"\aineo\{id}"),
            admin: true,
            enabled: Some(snapshot.enabled),
            reused: false,
        })
    }
    fn desktop(&self) -> Result<PathBuf> {
        let path = execute(&mut powershell(
            "[Environment]::GetFolderPath('DesktopDirectory')",
        )?)?;
        if path.is_empty() {
            return Err(invalid(Path::new("Desktop"), "无法确定桌面目录"));
        }
        registry::canonicalize(&path).map_err(io_error(Path::new(&path)))
    }
    fn survey(&self, from: &Path, id: &str) -> Result<Survey> {
        let output = execute(
            powershell(include_str!("survey.ps1"))?
                .env("AINEO_FROM", from)
                .env("AINEO_ID", id),
        )
        .map_err(|e| invalid(from, format!("软件「{id}」检查快捷方式和自启失败：{e}")))?;
        serde_json::from_str(&output)
            .map_err(|e| invalid(from, format!("无法读取软件「{id}」的系统信息：{e}")))
    }
    fn apply(&mut self, step: &Step) -> Result<()> {
        if let Step::Create {
            forward: true,
            action: Some(action),
            ..
        } = step
            && !checked_child(&action.exe)?.is_some_and(|meta| meta.is_file())
        {
            return Err(invalid(&action.exe, "根目录缺少自启命令 aineo.exe"));
        }
        let mut cmd = match step {
            Step::Com { path, register } => {
                let mut cmd = utility("regsvr32.exe")?;
                if !register {
                    cmd.arg("/u");
                }
                cmd.arg("/s").arg(path);
                cmd
            }
            Step::Key { name, value, kind } => {
                let mut cmd = utility("reg.exe")?;
                cmd.args([
                    "add",
                    r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
                    "/v",
                    name,
                    "/t",
                    kind,
                    "/d",
                    value,
                    "/f",
                ]);
                cmd
            }
            other => {
                let script = if let Step::Link { link: s, .. } = other {
                    if !checked_child(&s.path)?.is_some_and(|m| m.is_file()) {
                        return Err(invalid(&s.path, "找不到快捷方式"));
                    }
                    include_str!("link.ps1")
                } else {
                    include_str!("task.ps1")
                };
                let mut cmd = powershell(script)?;
                let json = serde_json::to_string(other)
                    .map_err(|e| invalid(Path::new("Windows"), format!("无法发送系统步骤：{e}")))?;
                cmd.env("AINEO_STEP", json);
                cmd
            }
        };
        execute(&mut cmd).map(|_| ())
    }
    fn elevate(&mut self, r: &Record, mode: Mode) -> Result<()> {
        let data = encode(r.dir(), &(mode, r))?;
        let path = request_path(r.dir(), &data);
        let output = result_path(&path);
        let exe = std::env::current_exe().map_err(io_error(r.dir()))?;
        let mut cmd = powershell(
            r#"
$child = Start-Process -FilePath $env:AINEO_EXE -Verb RunAs -WindowStyle Hidden -Wait -PassThru -ArgumentList ('elevated "' + $env:AINEO_REQUEST + '"')
exit $child.ExitCode
"#,
        )?;
        if checked_child(&output)?.is_some() {
            return Err(invalid(&output, "提权结果已存在，请先核对"));
        }
        write_new(&path, &data)?;
        let result = (|| {
            let status = execute(cmd.env("AINEO_EXE", exe).env("AINEO_REQUEST", &path));
            if checked_child(&output)?.is_none() {
                return Err(invalid(
                    &path,
                    match status {
                        Ok(_) => "未收到管理员执行结果".into(),
                        Err(e) => format!("用户拒绝提权或管理员进程失败：{e}"),
                    },
                ));
            }
            let result = read(&output);
            unlink(&output)?;
            let message: Option<String> = serde_json::from_str(&result?)
                .map_err(|e| invalid(&output, format!("提权结果无效：{e}")))?;
            if let Some(error) = message {
                return Err(invalid(r.dir(), error));
            }
            status.map(|_| ())
        })();
        match (result, unlink(&path)) {
            (Err(e), clean) => Err(rollback(&path, e, clean)),
            (Ok(()), clean) => clean,
        }
    }
}
fn request_path(dir: &Path, data: &[u8]) -> PathBuf {
    dir.join(format!(
        ".migration-{}.json",
        hex::encode(Sha256::digest(data))
    ))
}
fn result_path(file: &Path) -> PathBuf {
    file.with_extension("json.result.json")
}

/// 只接受本次生成的操作类型。根据本机登记和原始清单重建白名单，不解释外部命令。
pub fn elevated(home: &Home, file: &Path) -> Result<()> {
    let id = file
        .parent()
        .and_then(Path::file_name)
        .and_then(|s| s.to_str())
        .ok_or_else(|| invalid(file, "步骤文件路径无效"))?;
    let app = registry::info(home, id)?;
    if file.parent() != Some(&app.dir)
        || !file
            .file_name()
            .is_some_and(|s| s.to_string_lossy().starts_with(".migration-"))
    {
        return Err(invalid(file, "步骤文件必须位于已登记的软件文件夹内"));
    }
    let data = read(file)?;
    let (mode, r): (Mode, Record) =
        serde_json::from_str(&data).map_err(|e| invalid(file, format!("提权步骤无效：{e}")))?;
    if r.id != id || request_path(&app.dir, data.as_bytes()) != file {
        return Err(invalid(file, "提权步骤文件与登记不符"));
    }
    let lock = app.dir.join("migration.lock");
    checked_child(&lock)?;
    let parent = fs::File::open(&lock).map_err(io_error(&lock))?;
    match parent.try_lock() {
        Err(fs::TryLockError::WouldBlock) => {}
        Err(fs::TryLockError::Error(e)) => return Err(io_error(&lock)(e)),
        Ok(()) => return Err(invalid(file, "当前没有正在执行的迁移操作")),
    }
    let result_path = result_path(file);
    let mut result = fs::File::create_new(&result_path).map_err(io_error(&result_path))?;
    let outcome = (|| {
        if !matches!(mode, Mode::Takeover | Mode::Release) {
            stopped(home, &r.id, &Windows)?;
        }
        admin_steps(&mut Windows, &app, &r, mode)
    })();
    let message = outcome.as_ref().err().map(ToString::to_string);
    result
        .write_all(&encode(file, &message)?)
        .map_err(io_error(&result_path))?;
    outcome
}
