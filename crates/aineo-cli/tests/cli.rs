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
        json!([{"id":"web","name":"网页","version":"1.0","source":"copy","cwd":"app","running":false}])
    );
    assert_eq!(list["errors"][0]["folder"], "bad");
    assert!(!list["errors"][0]["reason"].as_str().unwrap().is_empty());
    assert_eq!(
        json_output(root, &["info", "web", "--json"]),
        json!({
            "id":"web","name":"网页","version":"1.0","description":"示例",
            "run":{"program":"npm","args":["run","dev"],"cwd":"app"},
            "source":{"kind":"copy"},"running":false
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

fn register_demo(root: &Path, entry: &str) {
    let src = root.join("demo");
    fs::create_dir(&src).unwrap();
    let output = aineo(root, &["register", src.to_str().unwrap(), "--entry", entry]);
    assert!(output.status.success(), "{output:?}");
}

#[test]
fn 加wait时退出码跟随软件() {
    // 场景：前台启动，终端收到标准输出和错误输出，退出码跟随软件且没有后台记录
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    #[cfg(windows)]
    {
        register_demo(root, "demo.cmd");
        fs::write(
            root.join("demo/demo.cmd"),
            "@echo hello\r\n@echo warning 1>&2\r\n@exit /b 37\r\n",
        )
        .unwrap();
    }
    #[cfg(not(windows))]
    register_demo(root, "sh -c 'echo hello; echo warning >&2; exit 37'");
    let output = aineo(root, &["run", "demo", "--wait"]);
    assert_eq!(output.status.code(), Some(37), "{output:?}");
    assert_eq!(String::from_utf8(output.stdout).unwrap().trim(), "hello");
    assert_eq!(String::from_utf8(output.stderr).unwrap().trim(), "warning");
    assert!(!root.join("apps/demo/logs/run.json").exists());
    assert!(!root.join("apps/demo/logs/latest.log").exists());
}

#[test]
fn 启动不存在的软件报错() {
    // 场景：启动未登记的软件，非零退出并指出缺失的软件 ID
    let tmp = tempfile::tempdir().unwrap();
    let output = aineo(tmp.path(), &["run", "absent"]);
    assert!(!output.status.success());
    assert!(
        String::from_utf8(output.stderr)
            .unwrap()
            .contains("没有这个软件：absent")
    );
}

#[test]
fn 运行记录损坏时列表保留软件并报告错误() {
    // 场景：单个软件运行记录损坏时，列表仍保留软件摘要并指出损坏路径，启动也不能覆盖记录
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    register_demo(root, "demo.exe");
    let logs = root.join("apps/demo/logs");
    fs::create_dir(&logs).unwrap();
    fs::write(logs.join("run.json"), "{").unwrap();
    let list = json_output(root, &["list", "--json"]);
    assert_eq!(list["apps"][0]["id"], "demo");
    assert_eq!(list["errors"][0]["folder"], "demo");
    assert!(
        list["errors"][0]["reason"]
            .as_str()
            .unwrap()
            .contains("run.json")
    );
    assert!(!aineo(root, &["run", "demo"]).status.success());
    assert_eq!(fs::read_to_string(logs.join("run.json")).unwrap(), "{");
}

#[test]
fn 后台启动和停止同步到列表和详情() {
    // 场景：默认后台启动，列表和详情显示运行中，停止后运行标记消失
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    #[cfg(windows)]
    register_demo(
        root,
        "powershell.exe -NoProfile -NonInteractive -Command 'Start-Sleep 5'",
    );
    #[cfg(not(windows))]
    register_demo(root, "sleep 5");
    let start = std::time::Instant::now();
    let mut cli = Command::new(env!("CARGO_BIN_EXE_aineo"))
        .env("AINEO_HOME", root)
        .args(["run", "demo"])
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    // Windows 子进程可能继承管道句柄，先等 CLI 进程退出，停止后再读到 EOF。
    let status = cli.wait().unwrap();
    let elapsed = start.elapsed();
    let text = aineo(root, &["list"]);
    let list = aineo(root, &["list", "--json"]);
    let info = aineo(root, &["info", "demo", "--json"]);
    let stop = aineo(root, &["stop", "demo"]);
    let output = cli.wait_with_output().unwrap();
    assert!(status.success(), "{output:?}");
    assert!(elapsed < std::time::Duration::from_secs(4));
    assert!(String::from_utf8(text.stdout).unwrap().contains("运行中"));
    assert_eq!(
        serde_json::from_slice::<Value>(&list.stdout).unwrap()["apps"][0]["running"],
        true
    );
    assert_eq!(
        serde_json::from_slice::<Value>(&info.stdout).unwrap()["running"],
        true
    );
    assert!(stop.status.success(), "{stop:?}");
    assert_eq!(
        json_output(root, &["info", "demo", "--json"])["running"],
        false
    );
    assert!(
        !String::from_utf8(aineo(root, &["list"]).stdout)
            .unwrap()
            .contains("运行中")
    );
}
mod common;
#[test]
fn 命令行改设置和新建软件() {
    // 场景：命令行新建软件，写入设置后关闭开关并查看设置
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    assert!(aineo(root, &["new", "刷题助手"]).status.success());
    common::add_toggle(&root.join("apps/shuatizhushou"));
    assert!(
        aineo(root, &["set", "shuatizhushou", "enabled", "true"])
            .status
            .success()
    );
    assert_eq!(
        json_output(root, &["settings", "shuatizhushou", "--json"])["toggles"][0]["state"],
        "on"
    );
    assert!(
        aineo(root, &["toggle", "shuatizhushou", "switch", "off"])
            .status
            .success()
    );
    assert_eq!(
        json_output(root, &["settings", "shuatizhushou", "--json"])["configs"][0]["settings"][0]["value"],
        false
    );
}
#[test]
fn 命令行写原文并按备份名还原() {
    // 场景：设置偏好、写配置原文并还原，guide 和新建软件内的规范相同
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    assert!(aineo(root, &["new", "sample"]).status.success());
    let dir = root.join("apps/sample");
    common::add_toggle(&dir);
    assert_eq!(
        aineo(root, &["guide"]).stdout,
        fs::read(dir.join("AINEO.md")).unwrap()
    );
    assert!(
        aineo(root, &["prefs", "--backup-keep", "3"])
            .status
            .success()
    );
    assert_eq!(
        String::from_utf8(aineo(root, &["prefs"]).stdout)
            .unwrap()
            .trim(),
        "backup_keep = 3"
    );
    let src = root.join("input.json");
    for text in ["{}", "[]"] {
        fs::write(&src, text).unwrap();
        assert!(
            aineo(
                root,
                &["config", "sample", "ui", "--write", src.to_str().unwrap()]
            )
            .status
            .success()
        );
    }
    let name = String::from_utf8(aineo(root, &["backups", "sample", "ui"]).stdout).unwrap();
    assert!(
        aineo(root, &["restore", "sample", "ui", name.trim()])
            .status
            .success()
    );
    assert_eq!(aineo(root, &["config", "sample", "ui"]).stdout, b"{}");
}
