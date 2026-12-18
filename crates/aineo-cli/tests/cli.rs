use serde_json::{Value, json};
use std::{
    fs,
    path::Path,
    process::{Command, Output},
};

fn aineo(root: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_aineo"))
        .env("AINEO_HOME", root)
        .args(args)
        .output()
        .unwrap()
}

fn json_output(root: &Path, args: &[&str]) -> Value {
    let output = aineo(root, args);
    assert!(output.status.success(), "{output:?}");
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn list和info支持json输出() {
    // 场景：有合法和损坏的清单时，列表返回摘要和错误，详情返回完整入口和来源
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    fs::create_dir_all(root.join("apps/web")).unwrap();
    fs::write(
        root.join("apps/web/aineo.toml"),
        r#"
id = "web"
name = "网页"
version = "1.0"
description = "示例"
[run]
program = "npm"
args = ["run", "dev"]
cwd = "app"
[source]
kind = "copy"
"#,
    )
    .unwrap();
    fs::create_dir(root.join("apps/bad")).unwrap();
    fs::write(root.join("apps/bad/aineo.toml"), "[").unwrap();
    let list = json_output(root, &["list", "--json"]);
    assert_eq!(
        list["apps"],
        json!([{"id":"web","name":"网页","version":"1.0","source":"copy","cwd":"app"}])
    );
    assert_eq!(list["errors"][0]["folder"], "bad");
    assert!(!list["errors"][0]["reason"].as_str().unwrap().is_empty());
    assert_eq!(
        json_output(root, &["info", "web", "--json"]),
        json!({
            "id":"web","name":"网页","version":"1.0","description":"示例",
            "run":{"program":"npm","args":["run","dev"],"cwd":"app"},
            "source":{"kind":"copy"}
        })
    );
    let text = String::from_utf8(aineo(root, &["list"]).stdout).unwrap();
    assert!(text.starts_with("web  网页  1.0  copy\n! bad："));
}

#[test]
fn 找不到软件时给出中文错误并失败退出() {
    // 场景：查询不存在的软件时，标准错误包含软件 ID，进程退出码为 1
    let tmp = tempfile::tempdir().unwrap();
    let output = aineo(tmp.path(), &["info", "absent", "--json"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    assert!(
        String::from_utf8(output.stderr)
            .unwrap()
            .contains("没有这个软件：absent")
    );
}

#[test]
fn 命令行能指定入口拷贝登记并彻底卸载() {
    // 场景：指定 ID 和含空格的参数拷贝登记，查询入口后彻底卸载，原文件仍在
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let src = root.join("src");
    fs::create_dir(&src).unwrap();
    fs::write(src.join("my script.py"), "pass").unwrap();
    let output = aineo(
        root,
        &[
            "register",
            src.to_str().unwrap(),
            "--id",
            "demo",
            "--entry",
            "python 'my script.py'",
            "--copy",
        ],
    );
    assert!(output.status.success(), "{output:?}");
    let info = json_output(root, &["info", "demo", "--json"]);
    assert_eq!(
        info["run"],
        json!({"program":"python","args":["my script.py"],"cwd":"app"})
    );
    fs::create_dir(root.join("apps/demo/config")).unwrap();
    assert!(
        aineo(root, &["uninstall", "demo", "--purge"])
            .status
            .success()
    );
    assert!(!root.join("apps/demo").exists());
    assert!(src.join("my script.py").is_file());
}

#[test]
fn 帮助列出安装参数与更新命令() {
    // 场景：查看安装和更新帮助，能发现所有可用的参数
    let tmp = tempfile::tempdir().unwrap();
    let out = aineo(tmp.path(), &["install", "--help"]);
    assert!(out.status.success(), "{out:?}");
    let help = String::from_utf8(out.stdout).unwrap();
    for flag in ["--id", "--asset", "--entry", "--no-verify"] {
        assert!(help.contains(flag), "{help}");
    }
    let out = aineo(tmp.path(), &["update", "--help"]);
    assert!(out.status.success(), "{out:?}");
    assert!(String::from_utf8(out.stdout).unwrap().contains("<ID>"));
}
