use super::*;
use crate::{
    registry::io_error,
    toggle::system::{execute, utility},
};
use std::io;
use winreg::{RegKey, enums::HKEY_CURRENT_USER};

pub(super) struct Windows;

const KEY: &str = r"Software\Classes\aineo";
const OPEN: &str = r"shell\open\command";

fn optional<T>(value: io::Result<T>) -> io::Result<Option<T>> {
    match value {
        Ok(value) => Ok(Some(value)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

fn powershell(script: &str, value: &str) -> Result<String> {
    let prelude =
        "$ErrorActionPreference='Stop'; [Console]::OutputEncoding=[Text.UTF8Encoding]::new($false)";
    execute(
        utility("WindowsPowerShell/v1.0/powershell.exe")?
            .env_remove("PSModulePath")
            .env("AINEO_VALUE", value)
            .args(["-NoProfile", "-NonInteractive", "-Command"])
            .arg(format!("{prelude}\n{script}")),
    )
}

impl System for Windows {
    fn path(&self) -> Result<String> {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        optional(
            hkcu.open_subkey("Environment")
                .and_then(|key| key.get_value("Path")),
        )
        .map(Option::unwrap_or_default)
        .map_err(io_error(Path::new(r"HKCU\Environment\Path")))
    }
    fn set_path(&mut self, value: &str) -> Result<()> {
        powershell(
            r#"
# 保留原有可展开变量的类型，防止 %LOCALAPPDATA% 等条目失效。
$key = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey('Environment', $true)
try {
    $expand = $key -and $key.GetValueNames() -contains 'Path' -and $key.GetValueKind('Path') -eq 'ExpandString'
    [Environment]::SetEnvironmentVariable('Path',$env:AINEO_VALUE,'User')
    if ($expand -and $env:AINEO_VALUE) {
        $key.SetValue('Path',$env:AINEO_VALUE,[Microsoft.Win32.RegistryValueKind]::ExpandString)
    }
} finally { if ($key) { $key.Dispose() } }
"#,
            value,
        )
        .map_err(|e| {
            invalid(
                Path::new(r"HKCU\Environment\Path"),
                format!("写入用户 PATH 失败：{e}"),
            )
        })?;
        Ok(())
    }

    fn protocol(&self) -> Result<Option<Protocol>> {
        let read = || -> io::Result<Option<Protocol>> {
            let hkcu = RegKey::predef(HKEY_CURRENT_USER);
            let Some(key) = optional(hkcu.open_subkey(KEY))? else {
                return Ok(None);
            };
            Ok(Some(Protocol {
                name: optional(key.get_value(""))?,
                marker: optional(key.get_value("URL Protocol"))?,
                command: optional(key.open_subkey(OPEN).and_then(|k| k.get_value("")))?,
            }))
        };
        read().map_err(io_error(Path::new(KEY)))
    }

    fn set_protocol(&mut self, protocol: Option<&Protocol>) -> Result<()> {
        fn value(key: &RegKey, name: &str, content: Option<&str>) -> io::Result<()> {
            match content {
                Some(s) => key.set_value(name, &s),
                None => optional(key.delete_value(name)).map(|_| ()),
            }
        }
        let write = || -> io::Result<()> {
            let hkcu = RegKey::predef(HKEY_CURRENT_USER);
            let Some(p) = protocol else {
                return optional(hkcu.delete_subkey_all(KEY)).map(|_| ());
            };
            let key = hkcu.create_subkey(KEY)?.0;
            value(&key, "", p.name.as_deref())?;
            value(&key, "URL Protocol", p.marker.as_deref())?;
            value(&key.create_subkey(OPEN)?.0, "", p.command.as_deref())
        };
        write().map_err(io_error(Path::new(KEY)))
    }

    fn shortcut(&self) -> Result<Option<String>> {
        let output = powershell(include_str!("shortcut.ps1"), "")?;
        Ok((!output.is_empty()).then_some(output))
    }
    fn set_shortcut(&mut self, target: Option<&str>) -> Result<()> {
        powershell(include_str!("shortcut.ps1"), target.unwrap_or("delete"))?;
        Ok(())
    }
}
