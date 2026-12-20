#![cfg(windows)]

use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
};
use tempfile::TempDir;

struct Install {
    tmp: TempDir,
    dir: PathBuf,
}

impl Install {
    fn new() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let dir = root.join("软件 aineo");
        fs::create_dir(root.join("temp")).unwrap();
        fs::write(root.join("aineo.exe"), "cli").unwrap();
        fs::write(root.join("aineo-desktop.exe"), "desktop").unwrap();
        let out = Command::new("powershell.exe")
            .env_remove("PSModulePath")
            .current_dir(root)
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                r#"
$ErrorActionPreference='Stop'
$zip='aineo-1.2.3-x86_64-windows.zip'
Compress-Archive -LiteralPath aineo.exe,aineo-desktop.exe -DestinationPath $zip
(Get-FileHash $zip).Hash + '  ' + $zip | Set-Content -Encoding ascii "$zip.sha256"
"#,
            ])
            .output()
            .unwrap();
        assert!(out.status.success(), "{out:?}");
        Self { tmp, dir }
    }
    fn old(&self) {
        fs::create_dir_all(self.dir.join("apps")).unwrap();
        fs::write(self.dir.join("apps/data"), "data").unwrap();
        fs::write(self.dir.join("settings.toml"), "prefs").unwrap();
        fs::write(self.dir.join("aineo.exe"), "old").unwrap();
        fs::write(self.dir.join("aineo-desktop.exe"), "gui").unwrap();
    }
    fn run(&self) -> Output {
        // 与 `irm … | iex` 一致：按 UTF-8 原样解码整个文件（保留 BOM）再当脚本块执行。
        Command::new("powershell.exe")
            .env_remove("PSModulePath")
            .env("TEMP", self.tmp.path().join("temp"))
            .env("TMP", self.tmp.path().join("temp"))
            .env(
                "AINEO_TEST_SCRIPT",
                Path::new(env!("CARGO_MANIFEST_DIR")).join("../../install.ps1"),
            )
            .env("AINEO_TEST_DIR", &self.dir)
            .env("AINEO_TEST_SOURCE", self.tmp.path())
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-ExecutionPolicy",
                "Bypass",
                "-Command",
                "$s = [Text.Encoding]::UTF8.GetString([IO.File]::ReadAllBytes($env:AINEO_TEST_SCRIPT)); \
                 & ([scriptblock]::Create($s)) -Dir $env:AINEO_TEST_DIR -Source $env:AINEO_TEST_SOURCE -SkipSetup",
            ])
            .output()
            .unwrap()
    }
    fn clean(&self) {
        assert_eq!(
            fs::read_dir(self.tmp.path().join("temp")).unwrap().count(),
            0
        );
        assert_eq!(fs::read_dir(&self.dir).unwrap().count(), 4);
    }
    fn check(&self, name: &str, expected: &str) {
        assert_eq!(fs::read_to_string(self.dir.join(name)).unwrap(), expected);
    }
}

#[test]
fn 新装到指定目录() {
    // 场景：指定带空格的中文目录，新装两个程序并打印位置
    let i = Install::new();
    let out = i.run();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(String::from_utf8_lossy(&out.stdout).contains(i.dir.to_str().unwrap()));
    i.check("aineo.exe", "cli");
    i.check("aineo-desktop.exe", "desktop");
}

#[test]
fn 重复运行只换程序() {
    // 场景：已有软件和偏好，升级只替换两个程序
    let i = Install::new();
    i.old();
    let out = i.run();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    i.check("aineo.exe", "cli");
    i.check("aineo-desktop.exe", "desktop");
    i.check("apps/data", "data");
    i.check("settings.toml", "prefs");
    i.clean();
}

#[test]
fn 正在运行时停下() {
    // 场景：目标桌面程序正在运行，提示退出且不改文件
    let i = Install::new();
    i.old();
    let exe = i.dir.join("aineo-desktop.exe");
    let ping = PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join("System32/ping.exe");
    fs::copy(&ping, &exe).unwrap();
    let mut child = Command::new(&exe)
        .args(["-t", "127.0.0.1"])
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    let out = i.run();
    child.kill().unwrap();
    child.wait().unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("先从托盘退出 aineo 再运行"));
    i.check("aineo.exe", "old");
    assert_eq!(fs::read(exe).unwrap(), fs::read(ping).unwrap());
    i.clean();
}

#[test]
fn 校验不符不动原安装() {
    // 场景：下载包被改动，校验失败，旧程序和临时目录原样
    let i = Install::new();
    i.old();
    fs::write(i.tmp.path().join("aineo-1.2.3-x86_64-windows.zip"), "bad").unwrap();
    let out = i.run();
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("校验"));
    i.check("aineo.exe", "old");
    i.check("aineo-desktop.exe", "gui");
    i.clean();
}

#[test]
fn 第二个程序无法替换时保留旧版() {
    // 场景：第二个目标被占用时，失败后两个旧程序都保留
    use std::os::windows::fs::OpenOptionsExt;
    let i = Install::new();
    i.old();
    let lock = fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(i.dir.join("aineo-desktop.exe"))
        .unwrap();
    let out = i.run();
    drop(lock);
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("aineo-desktop.exe"));
    i.check("aineo.exe", "old");
    i.check("aineo-desktop.exe", "gui");
    i.clean();
}

#[test]
fn 拒绝通过目录联接替换程序() {
    // 场景：指定目录被联接到另一文件夹时，不能改写联接目标里的程序
    let i = Install::new();
    let other = i.tmp.path().join("other");
    fs::create_dir(&other).unwrap();
    fs::write(other.join("aineo.exe"), "other").unwrap();
    let made = Command::new("powershell.exe")
        .env_remove("PSModulePath")
        .env("AINEO_LINK", &i.dir)
        .env("AINEO_OTHER", &other)
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "New-Item -ItemType Junction -Path $env:AINEO_LINK -Target $env:AINEO_OTHER",
        ])
        .output()
        .unwrap();
    assert!(made.status.success(), "{made:?}");
    let out = i.run();
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        fs::read_to_string(other.join("aineo.exe")).unwrap(),
        "other"
    );
    assert!(!other.join("aineo-desktop.exe").exists());
}
