use serde_json::Value;
use std::{fs, path::Path, process::Command};

fn register(root: &Path, id: &str, category: &str, program: &str) {
    let dir = root.join("apps").join(id);
    fs::create_dir_all(dir.join("app")).unwrap();
    fs::write(dir.join("app/demo.exe"), []).unwrap();
    fs::write(dir.join("aineo.toml"), format!(
        "id='{id}'\nname='示例'\ndescription='示例软件'\n{category}\n[run]\ncwd='app'\nprogram='{program}'\n[source]\nkind='copy'\n"
    )).unwrap();
}

fn check(root: &Path, args: &[&str], code: i32) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_aineo"))
        .env("AINEO_HOME", root)
        .arg("check")
        .args(args)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(code), "{out:?}");
    assert!(out.stderr.is_empty(), "{out:?}");
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn 只有建议也算通过() {
    // 场景：单个软件没问题或只有建议返回 0，有必须改返回 1，都不打印总数。
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    register(root, "demo", "category='开发'", "demo.exe");
    assert_eq!(check(root, &["demo"], 0).trim(), "demo  没有发现问题");
    register(root, "demo", "", "demo.exe");
    let text = check(root, &["demo"], 0);
    assert!(text.contains("demo  必须改 0 处，建议改 1 处"));
    assert!(!text.contains("共检查"));
    let json: Value = serde_json::from_str(&check(root, &["demo", "--json"], 0)).unwrap();
    assert_eq!(json["passed"], true);
    assert_eq!(json["apps"][0]["findings"][0]["level"], "should");
    register(root, "demo", "", "gone-demo.exe");
    let text = check(root, &["demo"], 1);
    assert!(text.contains("必须改  run.program  找不到入口程序「gone-demo.exe」"));
    assert!(text.contains("怎么改："));
    let out = Command::new(env!("CARGO_BIN_EXE_aineo"))
        .env("AINEO_HOME", root)
        .args(["check", "absent"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(
        String::from_utf8(out.stderr)
            .unwrap()
            .contains("没有这个软件")
    );
}

#[test]
fn 检查全部并给出总数() {
    // 场景：省略 ID 检查三类软件，文本按软件汇总，JSON 的状态、级别和位置一致。
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    register(root, "demo", "", "gone-demo.exe");
    register(root, "notes", "category='开发'", "demo.exe");
    register(root, "todo", "", "demo.exe");
    let text = check(root, &[], 1);
    assert!(text.contains("demo  必须改 1 处，建议改 1 处"));
    assert!(text.contains("notes  没有发现问题"));
    assert!(
        text.trim()
            .ends_with("共检查 3 个软件：1 个必须改，1 个只有建议，1 个没有问题")
    );
    let json: Value = serde_json::from_str(&check(root, &["--json"], 1)).unwrap();
    assert_eq!(json["passed"], false);
    let apps = json["apps"].as_array().unwrap();
    assert_eq!(apps.len(), 3);
    assert_eq!(apps[0]["id"], "demo");
    assert_eq!(apps[0]["passed"], false);
    let f = &apps[0]["findings"];
    assert_eq!(f[0]["level"], "must");
    assert_eq!(f[0]["at"], "run.program");
    assert!(f[0]["problem"].as_str().unwrap().contains("gone-demo.exe"));
    assert!(!f[0]["fix"].as_str().unwrap().is_empty());
    assert_eq!(f[1]["level"], "should");
    assert_eq!(f[1]["at"], "category");
    assert_eq!(
        apps[1],
        serde_json::json!({"id":"notes","passed":true,"findings":[]})
    );
    assert_eq!(apps[2]["passed"], true);
}
