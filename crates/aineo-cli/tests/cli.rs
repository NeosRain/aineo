#[test]
fn 设置列表标出默认值() {
    // 场景：命令行文本和 JSON 标明默认值，文件写有相同值时不标默认（issue #017）
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("apps/demo");
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("aineo.toml"),
        r#"id="demo"
name="样例"
[run]
program="demo.exe"
cwd="app"
[source]
kind="copy"
[[config]]
id="data"
path="data.json"
[[setting]]
id="fps"
config="data"
label="帧率"
type="number"
key="fps"
default=60
"#,
    )
    .unwrap();
    for default in [true, false] {
        if !default {
            fs::write(dir.join("data.json"), r#"{"fps":60}"#).unwrap();
        }
        let out = aineo(tmp.path(), &["settings", "demo"]);
        assert!(out.status.success());
        let text = String::from_utf8(out.stdout).unwrap();
        assert!(text.contains("帧率 = 60"));
        assert_eq!(text.contains("60（默认）"), default);
        let view = json_output(tmp.path(), &["settings", "demo", "--json"]);
        let fps = &view["configs"][0]["settings"][0];
        assert_eq!(fps["value"], 60);
        assert_eq!(fps["is_default"], default);
    }
}

#[test]
fn 命令行查看和打开界面() {
    // 场景：未声明界面时打开命令给出原因，声明后详情的文本和 JSON 都给出地址。
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("apps/demo");
    fs::create_dir_all(&dir).unwrap();
    let manifest = dir.join("aineo.toml");
    let base =
        "id='demo'\nname='样例'\n[run]\nprogram='demo.exe'\ncwd='app'\n[source]\nkind='copy'\n";
    fs::write(&manifest, base).unwrap();
    let output = aineo(tmp.path(), &["open", "demo"]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("没有声明界面地址"));
    fs::write(manifest, format!("{base}[ui]\nurl='https://localhost/'")).unwrap();
    let output = aineo(tmp.path(), &["info", "demo"]);
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("界面地址：https://localhost/"));
    let info = json_output(tmp.path(), &["info", "demo", "--json"]);
    assert_eq!(
        info["ui"],
        json!({"url":"https://localhost/","auto_open":false})
    );
}

#[test]
fn 命令行写入越界被拒绝() {
    // 场景：命令行写 999 超过清单上限，非零退出并提示数值越界（issue #011）
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("apps/demo");
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("aineo.toml"),
        r#"id="demo"
name="样例"
[run]
program="demo.exe"
cwd="app"
[source]
kind="copy"
[[config]]
id="data"
path="data.json"
[[setting]]
id="fps"
config="data"
label="帧率"
type="number"
key="fps"
max=240
"#,
    )
    .unwrap();
    let output = aineo(tmp.path(), &["set", "demo", "fps", "999"]);
    assert!(!output.status.success());
    let error = String::from_utf8(output.stderr).unwrap();
    assert!(error.contains("数值越界"), "{error}");
    assert!(!dir.join("data.json").exists());
    let view = json_output(tmp.path(), &["settings", "demo", "--json"]);
    let fps = &view["configs"][0]["settings"][0];
    assert_eq!(fps.get("min"), Some(&Value::Null));
    assert_eq!(fps["max"], json!(240.0));
}

#[test]
fn 目录校验() {
    // 场景：校验损坏的目录清单时，命令失败并指出具体文件，不生成索引
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    fs::create_dir_all(root.join("apps/demo")).unwrap();
    fs::write(root.join("apps/demo/aineo.toml"), "[bad").unwrap();
    let out = aineo(root, &["catalog", "check", root.to_str().unwrap()]);
    assert!(!out.status.success());
    let error = String::from_utf8(out.stderr).unwrap();
    assert!(
        error.contains("demo") && error.contains("aineo.toml"),
        "{error}"
    );
    assert!(!root.join("index.json").exists());
}

#[test]
fn 打印托盘菜单() {
    // 场景：CLI 打印托盘模型，未适配软件显示原名，操作没有禁用标记
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("apps/demo");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("aineo.toml"),"id='demo'\nname='样例'\n[run]\nprogram='demo.exe'\ncwd='app'\n[source]\nkind='copy'\n[[action]]\nid='reset'\nlabel='重置'\nargs=['--reset']").unwrap();
    let output = aineo(tmp.path(), &["tray"]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let menu: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(menu[0]["name"], "样例");
    let action = &menu[0]["items"][1];
    assert_eq!(action["kind"], "action");
    assert!(action.get("enabled").is_none());
}
#[test]
fn 设置主题偏好() {
    // 场景：通过 CLI 设置深色后，再次查看偏好仍显示深色（issue #006）
    let tmp = tempfile::tempdir().unwrap();
    let result = aineo(tmp.path(), &["prefs", "--theme", "dark"]);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let prefs = aineo(tmp.path(), &["prefs"]);
    assert!(prefs.status.success());
    assert_eq!(
        String::from_utf8(prefs.stdout).unwrap().trim(),
        "backup_keep = 10\ntheme = dark"
    );
}

#[test]
fn 迁移预演不改动() {
    // 场景：清单禁止迁移，预演仍输出位置和原因，不创建副本或记录
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("apps/x");
    fs::create_dir_all(&dir).unwrap();
    let text = "id='x'\nname='X'\nmigrate=false\n[run]\nprogram='x.exe'\ncwd='.'\n[source]\nkind='local'\npath='.'";
    fs::write(dir.join("aineo.toml"), text).unwrap();
    let plan = json_output(tmp.path(), &["migrate", "x", "--dry-run"]);
    assert!(plan["reason"].as_str().unwrap().contains("禁止"));
    assert!(Path::new(plan["to"].as_str().unwrap()).ends_with("apps/x/app"));
    assert_eq!(fs::read_to_string(dir.join("aineo.toml")).unwrap(), text);
    assert_eq!(fs::read_dir(dir).unwrap().count(), 1);
}

use serde_json::{Value, json};
use std::{
    fs,
    path::Path,
    process::{Command, Output},
    time::{Duration, Instant},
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
        json!([{"id":"web","name":"网页","version":"1.0","source":"copy","cwd":"app","running":false,"external":false}])
    );
    assert_eq!(list["errors"][0]["folder"], "bad");
    assert!(!list["errors"][0]["reason"].as_str().unwrap().is_empty());
    assert_eq!(
        json_output(root, &["info", "web", "--json"]),
        json!({
            "id":"web","name":"网页","version":"1.0","description":"示例",
            "run":{"program":"npm","args":["run","dev"],"cwd":"app"},
            "source":{"kind":"copy"},"running":false,"external":false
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
fn 命令行登记保留入口反斜杠() {
    // 场景：命令行指定子目录入口，重新读取清单时程序路径保留反斜杠（issue #010）
    let tmp = tempfile::tempdir().unwrap();
    register_demo(tmp.path(), r"bin\x.exe");
    let info = json_output(tmp.path(), &["info", "demo", "--json"]);
    assert_eq!(info["run"]["program"], r"bin\x.exe");
}

#[test]
fn 列表输出外部启动标记() {
    // 场景：登记正在运行的测试程序，列表和详情都标出外部启动（issue #004）
    let tmp = tempfile::tempdir().unwrap();
    let exe = std::env::current_exe().unwrap();
    register_demo(tmp.path(), &format!("'{}'", exe.display()));
    let list = json_output(tmp.path(), &["list", "--json"]);
    let info = json_output(tmp.path(), &["info", "demo", "--json"]);
    for app in [&list["apps"][0], &info] {
        assert_eq!(app["external"], true);
        assert_eq!(app["running"], true);
    }
}

#[test]
fn 不把其他目录的同名进程算作外部启动() {
    // 场景：测试进程与登记入口同名但位于不同目录，过期记录清理后仍应未运行（issue #004）
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let exe = std::env::current_exe().unwrap();
    let name = exe.file_name().unwrap();
    register_demo(root, name.to_str().unwrap());
    fs::write(root.join("demo").join(name), []).unwrap();
    let logs = root.join("apps/demo/logs");
    fs::create_dir(&logs).unwrap();
    let record = logs.join("run.json");
    fs::write(
        &record,
        json!({
            "pid": std::process::id(), "started_at": 1, "program": name.to_str().unwrap()
        })
        .to_string(),
    )
    .unwrap();
    let list = json_output(root, &["list", "--json"]);
    assert_eq!(list["errors"], json!([]));
    assert_eq!(list["apps"][0]["running"], false);
    assert_eq!(list["apps"][0]["external"], false);
    assert!(!record.exists());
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
fn 前台启动时输入输出照常传递() {
    // 场景：前台启动软件，软件读到调用方的输入，输出和退出码传回调用方（issue #015）
    use std::{io::Write, process::Stdio};

    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    #[cfg(windows)]
    {
        register_demo(root, "demo.cmd");
        fs::write(
            root.join("demo/demo.cmd"),
            "@echo off\r\nset /p line=\r\necho received-%line%\r\nexit /b 37\r\n",
        )
        .unwrap();
    }
    #[cfg(not(windows))]
    register_demo(root, "sh -c 'read line; echo received-$line; exit 37'");
    let mut child = Command::new(env!("CARGO_BIN_EXE_aineo"))
        .env("AINEO_HOME", root)
        .args(["run", "demo", "--wait"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    writeln!(child.stdin.take().unwrap(), "hello").unwrap();
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(37), "{output:?}");
    assert_eq!(
        String::from_utf8(output.stdout).unwrap().trim(),
        "received-hello"
    );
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

fn capture_launch(run: impl FnOnce(&Path) -> Output) -> Output {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    #[cfg(windows)]
    register_demo(
        root,
        "powershell.exe -NoProfile -NonInteractive -Command 'Start-Sleep 20'",
    );
    #[cfg(not(windows))]
    register_demo(root, "sleep 20");

    let start = Instant::now();
    let output = run(root);
    let elapsed = start.elapsed();
    let info = aineo(root, &["info", "demo", "--json"]);
    let stop = aineo(root, &["stop", "demo"]);
    assert!(output.status.success(), "{output:?}");
    assert!(elapsed < Duration::from_secs(8), "捕获输出耗时 {elapsed:?}");
    assert!(info.status.success(), "{info:?}");
    assert_eq!(
        serde_json::from_slice::<Value>(&info.stdout).unwrap()["running"],
        true
    );
    assert!(stop.status.success(), "{stop:?}");
    output
}

#[test]
fn 捕获输出启动常驻软件立即返回() {
    // 场景：脚本捕获启动命令的输出，立即收到已启动提示，软件仍在运行（issue #015）
    let output = capture_launch(|root| aineo(root, &["run", "demo"]));
    assert!(
        String::from_utf8(output.stdout)
            .unwrap()
            .contains("已启动：demo")
    );
}

#[cfg(windows)]
#[test]
fn 经cmd管道启动也立即返回() {
    // 场景：脚本捕获 cmd 管道的输出，立即收到过滤结果，软件仍在运行（issue #015）
    use std::os::windows::process::CommandExt;

    let output = capture_launch(|root| {
        Command::new("cmd.exe")
            .current_dir(Path::new(env!("CARGO_BIN_EXE_aineo")).parent().unwrap())
            .env("AINEO_HOME", root)
            .args(["/d", "/c"])
            .raw_arg(r".\aineo.exe run demo | findstr demo")
            .output()
            .unwrap()
    });
    assert!(String::from_utf8_lossy(&output.stdout).contains("demo"));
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
    let start = Instant::now();
    let output = aineo(root, &["run", "demo"]);
    let elapsed = start.elapsed();
    let text = aineo(root, &["list"]);
    let list = aineo(root, &["list", "--json"]);
    let info = aineo(root, &["info", "demo", "--json"]);
    let stop = aineo(root, &["stop", "demo"]);
    assert!(output.status.success(), "{output:?}");
    assert!(elapsed < Duration::from_secs(4));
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
        "backup_keep = 3\ntheme = system"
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

#[test]
fn 命令行改分类和标签() {
    // 场景：新增主分类并分配，增删标签，列表与详情显示主页和修改结果
    let tmp = tempfile::tempdir().unwrap();
    let h = tmp.path();
    fs::create_dir_all(h.join("apps/web")).unwrap();
    fs::write(h.join("apps/web/aineo.toml"),"id='web'\nname='Web'\nhomepage='https://example.org'\ntags=['old']\n[run]\nprogram='web'\ncwd='app'\n[source]\nkind='copy'").unwrap();
    for args in [
        &["categories", "--add", "网站"][..],
        &["category", "web", "网站"],
        &["tag", "web", "--add", "new", "--remove", "old"],
    ] {
        let o = aineo(h, args);
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    }
    let info = json_output(h, &["info", "web", "--json"]);
    assert_eq!(info["tags"], json!(["new"]));
    assert_eq!(info["category"], "网站");
    let list = json_output(h, &["list", "--json"]);
    assert_eq!(list["apps"][0]["homepage"], "https://example.org");
    assert_eq!(list["apps"][0]["category"], "网站");
    assert!(aineo(h, &["category", "web", "--clear"]).status.success());
    assert!(json_output(h, &["info", "web", "--json"])["category"].is_null());
}

#[cfg(debug_assertions)]
#[test]
fn api命令key只经标准输入() {
    // 场景：标准输入存入模拟值，只允许 get 输出，列表和错误不回显
    use std::{io::Write, process::Stdio};
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    fs::create_dir_all(root.join("apps/x")).unwrap();
    fs::write(
        root.join("apps/x/aineo.toml"),
        "id='x'\nname='X'\n[run]\nprogram='x.exe'\ncwd='.'\n[source]\nkind='copy'\n[api]",
    )
    .unwrap();
    let command = |args: &[&str]| {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_aineo"));
        cmd.env("AINEO_HOME", root)
            .env("AINEO_SECRETS_FILE", root.join("fake.json"))
            .arg("api")
            .args(args);
        cmd
    };
    let run = |args: &[&str]| {
        let out = command(args).output().unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap()
    };
    run(&[
        "add",
        "relay",
        "--name",
        "中转",
        "--kind",
        "openai",
        "--base-url",
        "https://example.com/v1",
    ]);
    run(&["default", "relay"]);
    let bad = command(&["key", "relay", "fake-value"]).output().unwrap();
    assert!(!bad.status.success());
    assert!(!String::from_utf8_lossy(&bad.stderr).contains("fake-value"));
    let mut child = command(&["key", "relay"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"fake-value\r\nignored\n")
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success() && !String::from_utf8_lossy(&out.stdout).contains("fake-value"));
    run(&["edit", "relay", "--model", "chat"]);
    assert_eq!(
        serde_json::from_str::<Value>(&run(&["get", "x", "--json"])).unwrap(),
        json!({"base_url":"https://example.com/v1","key":"fake-value","model":"chat"})
    );
    let list = run(&["list"]);
    assert!(list.contains("relay") && !list.contains("fake-value"));
    run(&["use", "x", "none"]);
    assert!(!run(&["get", "x", "--json"]).contains("fake-value"));
    run(&["rm", "relay"]);
    assert!(!run(&["list"]).contains("relay"));
}

#[cfg(all(windows, debug_assertions))]
#[test]
fn 启动只向声明连接的软件注入() {
    // 场景：前台启动同一软件，仅有声明且已存 key 时子进程能看到改名后的变量
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let dir = root.join("apps/x");
    fs::create_dir_all(&dir).unwrap();
    fs::write(root.join("connections.toml"),"default='a'\n[[connection]]\nid='a'\nname='测试'\nkind='openai'\nbase_url='https://example.com'").unwrap();
    let fake = root.join("fake.json");
    let run = |api: &str| {
        fs::write(dir.join("aineo.toml"),format!("id='x'\nname='X'\n[run]\nprogram='cmd.exe'\nargs=['/d','/c','if defined AINEO_TEST_INJECTED exit 42']\ncwd='.'\n[source]\nkind='copy'\n{api}")).unwrap();
        Command::new(env!("CARGO_BIN_EXE_aineo"))
            .env("AINEO_HOME", root)
            .env("AINEO_SECRETS_FILE", &fake)
            .env_remove("AINEO_TEST_INJECTED")
            .args(["run", "x", "--wait"])
            .output()
            .unwrap()
            .status
            .code()
    };
    let api = "[api]\nkey_env='AINEO_TEST_INJECTED'";
    assert_eq!(run(api), Some(0));
    fs::write(&fake, r#"{"a":"fake-value"}"#).unwrap();
    assert_eq!(run(""), Some(0));
    assert_eq!(run(api), Some(42));
}

#[test]
fn 最高权限开关提示接管() {
    // 场景：普通权限关闭最高权限任务，CLI 失败并输出中文接管提示（issue #008）
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let dir = root.join("apps/x");
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("aineo.toml"),
        r#"id='x'
name='X'
[run]
program='x.exe'
cwd='app'
[source]
kind='copy'
[[toggle]]
id='enabled'
label='开关'
controls=['autostart']
autostart={schtask='Old'}"#,
    )
    .unwrap();
    // 仅在临时系统目录模拟只读查询，不访问真实任务。
    let ps = root.join("System32/WindowsPowerShell/v1.0");
    fs::create_dir_all(&ps).unwrap();
    let src = root.join("query.rs");
    fs::write(
        &src,
        r#"fn main() {
        let query=std::env::args().last().unwrap();
        if query.contains("Get-ScheduledTask") && query.contains("RunLevel") {
            println!("False");
        } else if query.contains(".Enabled") { println!("True"); }
    }"#,
    )
    .unwrap();
    assert!(
        Command::new("rustc")
            .arg(src)
            .arg("-o")
            .arg(ps.join("powershell.exe"))
            .status()
            .unwrap()
            .success()
    );
    let output = Command::new(env!("CARGO_BIN_EXE_aineo"))
        .env("AINEO_HOME", root)
        .env("SystemRoot", root)
        .args(["toggle", "x", "enabled", "off"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    let error = String::from_utf8(output.stderr).unwrap();
    assert!(
        error.contains("接管自启") && !error.contains('�'),
        "{error}"
    );
}

#[cfg(windows)]
#[test]
fn 隐藏自启命令按标记后台启动() {
    // 场景：计划任务调用隐藏命令时，关闭返回成功，开启按入口启动并写运行记录（issue #008）
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("apps/x");
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("aineo.toml"),
        r#"id='x'
name='X'
[run]
program='cmd.exe'
args=['/d','/c','exit 0']
cwd='.'
[source]
kind='copy'
[[toggle]]
id='boot'
label='开机自启'
controls=['autostart']
autostart={aineo='x'}"#,
    )
    .unwrap();
    let state = dir.join("autostart.json");
    let record = dir.join("logs/run.json");
    fs::write(&state, r#"{"enabled":false}"#).unwrap();
    let disabled = aineo(tmp.path(), &["autostart", "x"]);
    assert!(disabled.status.success(), "{disabled:?}");
    assert!(!record.exists());
    fs::write(&state, r#"{"enabled":true}"#).unwrap();
    let enabled = aineo(tmp.path(), &["autostart", "x"]);
    assert!(enabled.status.success(), "{enabled:?}");
    let data: Value = serde_json::from_slice(&fs::read(record).unwrap()).unwrap();
    assert_eq!(data["program"], "cmd.exe");
    assert!(
        !String::from_utf8(aineo(tmp.path(), &["--help"]).stdout)
            .unwrap()
            .contains("autostart")
    );
}

#[test]
fn 接管命令要求明确指定开关() {
    // 场景：接管参数和 on/off 互斥，指定非计划任务开关时不触发提权（issue #008）
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("apps/x");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("aineo.toml"),"id='x'\nname='X'\n[run]\nprogram='x.exe'\ncwd='.'\n[source]\nkind='copy'\n[[toggle]]\nid='boot'\nlabel='开机自启'\ncontrols=['autostart']\nautostart={run_key='x'}").unwrap();
    let out = aineo(tmp.path(), &["toggle", "x", "boot", "--takeover"]);
    assert!(!out.status.success());
    assert!(
        String::from_utf8(out.stderr)
            .unwrap()
            .contains("没有可接管的计划任务")
    );
    for args in [
        vec!["toggle", "x", "boot", "off", "--takeover"],
        vec!["toggle", "x", "boot"],
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_aineo"))
            .env("AINEO_HOME", tmp.path())
            .env("SystemRoot", tmp.path())
            .args(&args)
            .output()
            .unwrap();
        assert!(!output.status.success());
        assert!(
            String::from_utf8(output.stderr)
                .unwrap()
                .contains("命令参数错误")
        );
    }
}

#[test]
fn 启停失败也有动态() {
    // 场景：命令行停止不存在的软件，按本人和软件筛选能查到失败原因
    let tmp = tempfile::tempdir().unwrap();
    assert!(!aineo(tmp.path(), &["stop", "absent"]).status.success());
    let rows = json_output(
        tmp.path(),
        &["activity", "--me", "--app", "absent", "--failed", "--json"],
    );
    assert_eq!(rows[0]["action"], "stop");
    assert!(rows[0]["error"].as_str().unwrap().contains("absent"));
}

#[test]
fn 动态命令筛选() {
    // 场景：命令行操作失败且已有成功记录，只看失败时标明命令行来源
    let tmp = tempfile::tempdir().unwrap();
    fs::write(
        tmp.path().join("activity.jsonl"),
        concat!(
            r#"{"time":1,"actor":"aineo","action":"stop","app":"x","ok":true,"detail":""}"#,
            "\n"
        ),
    )
    .unwrap();
    assert!(
        !aineo(tmp.path(), &["action", "demo", "missing"])
            .status
            .success()
    );
    let rows = json_output(tmp.path(), &["activity", "--failed", "--json"]);
    assert_eq!(rows.as_array().unwrap().len(), 1);
    assert_eq!(rows[0]["actor"], "命令行");
    assert_eq!(rows[0]["ok"], false);
    assert!(rows[0]["error"].is_string());
}

#[test]
fn 信息输出可读() {
    // 场景：查看入口，省略空参数并用引号包住带空格的参数
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("apps/demo");
    fs::create_dir_all(&dir).unwrap();
    for args in ["[]", "['run','a b']"] {
        fs::write(dir.join("aineo.toml"),format!("id='demo'\nname='Demo'\n[run]\nprogram='demo.exe'\ncwd='app'\nargs={args}\n[source]\nkind='copy'")).unwrap();
        let output = aineo(tmp.path(), &["info", "demo"]);
        assert!(output.status.success());
        let text = String::from_utf8(output.stdout).unwrap();
        if args == "[]" {
            assert!(!text.contains("参数"));
        } else {
            assert!(text.lines().any(|s| s == "参数：run \"a b\""));
        }
    }
}

#[test]
fn 生成和列出软件目录() {
    // 场景：校验合法目录不落盘，生成索引后从同源缓存离线列出软件和安装状态
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("catalog");
    let root = tmp.path();
    fs::create_dir_all(dir.join("apps/tool")).unwrap();
    fs::write(dir.join("apps/tool/aineo.toml"), "id='tool'\nname='Tool'\n[run]\nprogram='tool.exe'\ncwd='app'\n[source]\nkind='github-release'\nrepo='owner/tool'\nentry='tool.exe --quiet'").unwrap();
    let path = dir.to_str().unwrap();
    assert!(aineo(root, &["catalog", "check", path]).status.success());
    assert!(!dir.join("index.json").exists());
    assert!(aineo(root, &["catalog", "build", path]).status.success());
    let mut index: Value =
        serde_json::from_slice(&fs::read(dir.join("index.json")).unwrap()).unwrap();
    assert_eq!(index["apps"][0]["entry"], "tool.exe --quiet");
    assert!(index.get("stale").is_none());
    fs::write(
        root.join("settings.toml"),
        "catalog_url='https://127.0.0.1:1/'",
    )
    .unwrap();
    fs::create_dir(root.join("cache")).unwrap();
    index["catalog_url"] = json!("https://127.0.0.1:1");
    fs::write(root.join("cache/catalog.json"), index.to_string()).unwrap();
    let list = json_output(root, &["catalog", "list", "--json"]);
    assert_eq!(list["apps"][0]["id"], "tool");
    assert_eq!(list["apps"][0]["status"], "available");
    assert_eq!(list["stale"], false);
}

#[test]
fn 列出可更新软件() {
    // 场景：当天已检查过，outdated --json 给出软件版本变化。
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    fs::create_dir(root.join("cache")).unwrap();
    fs::create_dir_all(root.join("apps/demo")).unwrap();
    fs::write(
        root.join("apps/demo/aineo.toml"),
        r#"id='demo'
name='Demo'
version='v1'
[run]
program='demo.exe'
cwd='app'
[source]
kind='github-release'
repo='org/demo'
tag='v1'
asset='demo.exe'
verified=false
sha256=''"#,
    )
    .unwrap();
    let now = Command::new("powershell.exe")
        .args(["-NoProfile", "-Command", "Get-Date -Format o"])
        .output()
        .unwrap();
    let date = String::from_utf8(now.stdout).unwrap();
    let cached = json!({
        "checked_at": date.trim(),
        "apps": [{"id":"demo","from":"v1","to":"v2"}],
        "aineo": null,
        "error": null,
    });
    fs::write(root.join("cache/updates.json"), cached.to_string()).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_aineo"))
        .env("AINEO_HOME", root)
        .env("AINEO_GITHUB_API", "http://127.0.0.1:1")
        .env_remove("GITHUB_TOKEN")
        .args(["outdated", "--json"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let report: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(report["apps"], json!([{"id":"demo","from":"v1","to":"v2"}]));
    assert_eq!(report["error"], Value::Null);
}

#[test]
fn 命令行开关自动检查更新() {
    // 场景：在命令行关闭再开启每日检查，设置文件记录布尔值。
    let tmp = tempfile::tempdir().unwrap();
    for (state, expected) in [
        ("off", "auto_update_check = false"),
        ("on", "auto_update_check = true"),
    ] {
        let out = aineo(tmp.path(), &["prefs", "--auto-update-check", state]);
        assert!(out.status.success(), "{out:?}");
        assert_eq!(
            fs::read_to_string(tmp.path().join("settings.toml"))
                .unwrap()
                .trim(),
            expected
        );
    }
}

#[test]
fn 命令行套用与撤回方案() {
    // 场景：命令行确认套用后改值，再撤回还原原文
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    assert!(aineo(root, &["new", "sample"]).status.success());
    let dir = root.join("apps/sample");
    common::add_toggle(&dir);
    let path = dir.join("config/ui.json");
    fs::write(&path, r#"{"enabled":true}"#).unwrap();
    let file = root.join("sample.aineo-profile");
    fs::write(
        &file,
        "version=1\napp='sample'\nname='关闭'\ndescription=''\n[settings]\nenabled=false",
    )
    .unwrap();
    let run = |args: &[&str]| {
        let out = aineo(root, args);
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        out
    };
    let f = file.to_str().unwrap();
    let preview = run(&["profile", "preview", "sample", f]);
    assert!(String::from_utf8_lossy(&preview.stdout).contains("enabled"));
    let cancel = run(&["profile", "apply", "sample", f]);
    assert!(String::from_utf8_lossy(&cancel.stdout).contains("change"));
    assert!(String::from_utf8_lossy(&cancel.stderr).contains("确认"));
    assert_eq!(fs::read_to_string(&path).unwrap(), r#"{"enabled":true}"#);
    run(&["profile", "apply", "sample", f, "--yes"]);
    assert_eq!(
        serde_json::from_slice::<Value>(&fs::read(&path).unwrap()).unwrap()["enabled"],
        false
    );
    run(&["profile", "undo", "sample"]);
    assert_eq!(fs::read_to_string(path).unwrap(), r#"{"enabled":true}"#);
    run(&["profile", "export", "sample", "-o", f, "--name", "示例"]);
    assert!(fs::read_to_string(file).unwrap().contains("示例"));
}

#[test]
fn 列出并修改快捷键() {
    // 场景：命令行设置一组、多组和清空，列表优先列出冲突，空组合显示为 null。
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let dir = root.join("apps/demo");
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("aineo.toml"),
        r#"id="demo"
name="样例"
[run]
program="demo.exe"
cwd="app"
[source]
kind="copy"
[[config]]
id="data"
path="data.json"
apply="hot"
[[setting]]
id="show"
label="显示"
type="hotkey"
hotkey_format="portable-list"
config="data"
key="show"
[[hotkey]]
id="hide"
label="隐藏"
keys="Ctrl+Alt+Shift+F23"
"#,
    )
    .unwrap();
    // 总表还会列出这台电脑上别的软件占用的组合，只看样例自己的。
    let list = || {
        let view = json_output(root, &["hotkeys", "--json"]);
        let rows = view["rows"].as_array().unwrap().iter();
        rows.filter(|row| row["app_id"] == "demo")
            .cloned()
            .collect::<Vec<_>>()
    };
    assert_eq!(list()[0]["combo"], Value::Null);
    assert_eq!(list()[0]["multiple"], true);
    json_output(root, &["set", "demo", "show", "alt+control+shift+f21"]);
    assert_eq!(list()[0]["combo"], "Ctrl+Alt+Shift+F21");
    json_output(
        root,
        &[
            "set",
            "demo",
            "show",
            "Ctrl+Alt+Shift+F22, ctrl+alt+shift+f23",
        ],
    );
    let view = list();
    assert_eq!(view.len(), 3);
    assert_eq!(view[0]["combo"], "Ctrl+Alt+Shift+F23");
    assert_eq!(view[1]["conflict"], true);
    let out = aineo(root, &["hotkeys"]);
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(
        out.status.success()
            && text.contains("冲突")
            && text.contains("显示")
            && text.contains("Ctrl+Alt+Shift+F23")
    );
    json_output(root, &["set", "demo", "show", ""]);
    assert_eq!(list()[0]["combo"], Value::Null);
    assert_eq!(
        serde_json::from_str::<Value>(&fs::read_to_string(dir.join("data.json")).unwrap()).unwrap(),
        json!({"show":[]})
    );
}
