use crate::util::{self, Res};
use std::{fs, path::Path, process::Command};

pub fn run(args: &[String]) -> Res {
    let root = util::repo_root()?;
    let from = match args {
        [] => {
            util::run(
                &root,
                "cmd",
                &["/C", "pnpm", "--dir", "apps/desktop", "build"],
            )?;
            util::run(
                &root,
                "cargo",
                &[
                    "build",
                    "--release",
                    "--locked",
                    "-p",
                    "aineo-cli",
                    "-p",
                    "aineo-desktop",
                    "--features",
                    "tauri/custom-protocol",
                    "--target",
                    "x86_64-pc-windows-msvc",
                ],
            )?;
            let target = std::env::var_os("CARGO_TARGET_DIR").unwrap_or_else(|| "target".into());
            root.join(target).join("x86_64-pc-windows-msvc/release")
        }
        [skip, flag, path] if skip == "--skip-build" && flag == "--from" => {
            Path::new(path).to_owned()
        }
        _ => return Err("用法：cargo xtask package [--skip-build --from <目录>]".into()),
    };
    archive(&from, &root.join("work/dist"))
}

fn archive(from: &Path, dist: &Path) -> Res {
    fs::create_dir_all(dist).map_err(|e| format!("创建「{}」失败：{e}", dist.display()))?;
    let name = format!("aineo-{}-x86_64-windows.zip", env!("CARGO_PKG_VERSION"));
    let zip = dist.join(name);
    let status = Command::new("powershell.exe")
        .env_remove("PSModulePath")
        .env("AINEO_FROM", from)
        .env("AINEO_ZIP", &zip)
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            r#"
$ErrorActionPreference='Stop'
$zip=$env:AINEO_ZIP
$files='aineo.exe','aineo-desktop.exe' | ForEach-Object { Join-Path $env:AINEO_FROM $_ }
Compress-Archive -LiteralPath $files -DestinationPath $zip -Force
$hash=(Get-FileHash -Algorithm SHA256 -LiteralPath $zip).Hash.ToLowerInvariant()
$hash + '  ' + [IO.Path]::GetFileName($zip) | Set-Content -Encoding ascii -LiteralPath "$zip.sha256"
"#,
        ])
        .status()
        .map_err(|e| format!("启动 PowerShell 失败：{e}"))?;
    if !status.success() {
        return Err(format!("打包「{}」失败：{status}", from.display()));
    }
    println!("已生成「{}」及 .sha256", zip.display());
    Ok(())
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn 打包产出压缩包和校验() {
        // 场景：构建目录有其他文件，只打包两个 exe，校验行包含实际哈希和文件名
        let tmp = std::env::temp_dir().join(format!(
            "aineo-package-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&tmp).unwrap();
        for file in ["aineo.exe", "aineo-desktop.exe", "settings.toml"] {
            fs::write(tmp.join(file), file).unwrap();
        }
        let dist = tmp.join("dist");
        let verify = r#"
$ErrorActionPreference='Stop'
$name='aineo-0.1.0-x86_64-windows.zip'
$hash=(Get-FileHash -Algorithm SHA256 -LiteralPath $name).Hash.ToLowerInvariant()
if ((Get-Content -Raw "$name.sha256").TrimEnd() -cne "$hash  $name") { throw '校验行不匹配' }
Add-Type -AssemblyName System.IO.Compression.FileSystem
$zip=[IO.Compression.ZipFile]::OpenRead((Resolve-Path $name))
try {
    $names=$zip.Entries.FullName
    [Array]::Sort($names,[StringComparer]::Ordinal)
    $names -join ','
} finally { $zip.Dispose() }
"#;
        let result = archive(&tmp, &dist).and_then(|_| {
            let out = Command::new("powershell.exe")
                .env_remove("PSModulePath")
                .current_dir(&dist)
                .args(["-NoProfile", "-NonInteractive", "-Command", verify])
                .output()
                .map_err(|e| e.to_string())?;
            if !out.status.success() {
                return Err(String::from_utf8_lossy(&out.stderr).into_owned());
            }
            Ok(String::from_utf8(out.stdout).unwrap())
        });
        fs::remove_dir_all(tmp).unwrap();
        assert_eq!(result.unwrap().trim(), "aineo-desktop.exe,aineo.exe");
    }
}
