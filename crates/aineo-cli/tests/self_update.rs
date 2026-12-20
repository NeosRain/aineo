#![cfg(windows)]

#[path = "../../aineo-core/src/self_update/helper.rs"]
mod helper;

use serde_json::Value;
use std::{
    fs,
    path::Path,
    process::{Command, Stdio},
    time::Duration,
};

fn fixture() -> tempfile::TempDir {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    fs::create_dir(root.join("程序 目录")).unwrap();
    fs::create_dir(root.join("cache")).unwrap();
    fs::write(root.join("程序 目录/aineo.exe"), "old").unwrap();
    fs::write(root.join("程序 目录/aineo-desktop.exe"), "old desktop").unwrap();
    fs::write(root.join("aineo.exe"), "new").unwrap();
    fs::write(root.join("aineo-desktop.exe"), "new desktop").unwrap();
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
(Get-FileHash $zip).Hash | Set-Content -Encoding ascii "$zip.sha256"
"#,
        ])
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    tmp
}

fn run(root: &Path) -> std::process::Child {
    helper::spawn(
        &root.join("程序 目录"),
        &root.join("cache"),
        false,
        Some(root),
    )
    .unwrap()
}

fn result(root: &Path) -> Value {
    let data = fs::read(root.join("cache/self-update.json")).unwrap();
    let result: Value = serde_json::from_slice(&data).unwrap();
    assert!(result["time"].is_string());
    result
}

#[test]
fn 等待退出后替换() {
    // 场景：临时目录中的测试进程退出后，助手才替换两个程序并记录版本。
    let tmp = fixture();
    let root = tmp.path();
    fs::write(
        root.join("cache/self-update.json"),
        r#"{"ok":false,"error":"上次失败","time":"2025-01-01"}"#,
    )
    .unwrap();
    let target = root.join("程序 目录/aineo.exe");
    fs::copy(std::env::var_os("ComSpec").unwrap(), &target).unwrap();
    let mut child = Command::new(&target)
        .args(["/D", "/Q"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    let mut helper = run(root);
    std::thread::sleep(Duration::from_secs(2));
    assert!(child.try_wait().unwrap().is_none());
    assert!(helper.try_wait().unwrap().is_none());
    drop(child.stdin.take());
    child.wait().unwrap();
    helper.wait().unwrap();
    let data = result(root);
    assert_eq!(data["ok"], true, "{data}");
    assert_eq!(data["version"], "1.2.3");
    let home = aineo_core::home::Home::new(root);
    let result = aineo_core::self_update::take_result(&home)
        .unwrap()
        .unwrap();
    assert_eq!(result.version.as_deref(), Some("1.2.3"));
    assert!(
        aineo_core::self_update::take_result(&home)
            .unwrap()
            .is_none()
    );
    assert_eq!(fs::read_dir(root.join("cache")).unwrap().count(), 0);
    assert_eq!(fs::read_to_string(target).unwrap(), "new");
    assert_eq!(
        fs::read_to_string(root.join("程序 目录/aineo-desktop.exe")).unwrap(),
        "new desktop"
    );
}

#[test]
fn 失败保留旧版并记原因() {
    // 场景：本地包校验失败，两个旧程序不变且结果包含校验原因。
    let tmp = fixture();
    let root = tmp.path();
    fs::write(
        root.join("aineo-1.2.3-x86_64-windows.zip.sha256"),
        "0".repeat(64),
    )
    .unwrap();
    run(root).wait().unwrap();
    let data = result(root);
    assert_eq!(data["ok"], false);
    assert!(data["error"].as_str().unwrap().contains("SHA256"), "{data}");
    assert_eq!(
        fs::read_to_string(root.join("程序 目录/aineo.exe")).unwrap(),
        "old"
    );
    assert_eq!(
        fs::read_to_string(root.join("程序 目录/aineo-desktop.exe")).unwrap(),
        "old desktop"
    );
}
