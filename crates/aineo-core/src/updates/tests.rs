use super::*;
use crate::home::Home;
use std::{env, fs, process::Command, thread};
use tiny_http::{Response, Server};

// 和安装测试一样，在子进程里覆盖 GitHub API，避免污染并行运行的用例。
fn scenario(run: impl FnOnce(&Home)) {
    if let Some(root) = env::var_os("AINEO_UPDATES_TEST_ROOT") {
        run(&Home::new(root));
        return;
    }
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    fs::create_dir_all(root.join("apps/demo")).unwrap();
    fs::write(
        root.join("apps/demo/aineo.toml"),
        r#"
id="demo"
name="Demo"
version="v1"
[run]
program="demo.exe"
cwd="app"
[source]
kind="github-release"
repo="org/demo"
tag="v1"
asset="demo.exe"
sha256=""
verified=false
"#,
    )
    .unwrap();
    let server = Server::http("127.0.0.1:0").unwrap();
    thread::scope(|scope| {
        scope.spawn(|| {
            let mut count = 0;
            while let Ok(req) = server.recv() {
                count += 1;
                fs::write(root.join("count"), count.to_string()).unwrap();
                if root.join("offline").exists() {
                    req.respond(Response::empty(503)).unwrap();
                    continue;
                }
                let tag = match req.url() {
                    "/repos/org/demo/releases/latest" => "v2",
                    "/repos/NeosRain/aineo/releases/latest" => "v0.1.10",
                    path => panic!("意外请求 {path}"),
                };
                req.respond(Response::from_string(
                    serde_json::json!({"tag_name":tag,"assets":[]}).to_string(),
                ))
                .unwrap();
            }
        });
        let mut cmd = Command::new(env::current_exe().unwrap());
        for key in ["HTTP_PROXY", "HTTPS_PROXY", "ALL_PROXY", "GITHUB_TOKEN"] {
            cmd.env_remove(key);
        }
        let out = cmd
            .args(["--exact", thread::current().name().unwrap(), "--nocapture"])
            .env("AINEO_UPDATES_TEST_ROOT", root)
            .env(
                "AINEO_GITHUB_API",
                format!("http://{}", server.server_addr()),
            )
            .output();
        server.unblock();
        let out = out.unwrap();
        assert!(
            out.status.success() && String::from_utf8_lossy(&out.stdout).contains("1 passed"),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
    });
}

#[test]
fn 列出可更新项() {
    // 场景：软件和 aineo 都有新版，检查给出两个版本变化并缓存。
    scenario(|home| {
        let report = check(home, false).unwrap();
        assert_eq!(report.error, None);
        assert_eq!(
            serde_json::to_value(report.apps).unwrap(),
            serde_json::json!([{"id":"demo","from":"v1","to":"v2"}])
        );
        assert_eq!(
            serde_json::to_value(report.aineo).unwrap(),
            serde_json::json!({"current":"0.1.0","latest":"0.1.10"})
        );
        assert!(home.root.join("cache/updates.json").is_file());
    });
}

#[test]
fn 每天只查一次() {
    // 场景：当天再次检查命中缓存，强制刷新才再次查询两个仓库。
    scenario(|home| {
        let count = || fs::read_to_string(home.root.join("count")).unwrap();
        check(home, false).unwrap();
        assert_eq!(count(), "2");
        check(home, false).unwrap();
        assert_eq!(count(), "2");
        check(home, true).unwrap();
        assert_eq!(count(), "4");
    });
}

#[test]
fn 断网保留上次结果() {
    // 场景：已有结果时服务返回 503，保留两个更新并给出错误。
    scenario(|home| {
        check(home, false).unwrap();
        fs::write(home.root.join("offline"), "").unwrap();
        let report = check(home, true).unwrap();
        assert!(report.error.unwrap().contains("503"));
        assert_eq!(report.apps[0].to, "v2");
        assert_eq!(report.aineo.unwrap().latest, "0.1.10");
    });
}

#[test]
fn 版本比较() {
    // 场景：按各段数字比较版本，并忽略标签前缀 v。
    assert!(newer("0.1.0", "v0.1.10").unwrap());
    assert!(newer("v0.1.10", "0.2.0").unwrap());
    assert!(!newer("0.1.10", "0.1.9").unwrap());
    assert!(!newer("0.2.0", "v0.2.0").unwrap());
}

#[test]
fn 跨日后重新检查() {
    // 场景：缓存记录的是以前的日期，当天首次打开应重新查询。
    scenario(|home| {
        fs::create_dir(home.root.join("cache")).unwrap();
        fs::write(
            home.root.join("cache/updates.json"),
            r#"{"checked_at":"2020-01-01T23:59:59+08:00","apps":[],"aineo":null,"error":null}"#,
        )
        .unwrap();
        assert_eq!(check(home, false).unwrap().apps[0].to, "v2");
        assert_eq!(fs::read_to_string(home.root.join("count")).unwrap(), "2");
    });
}

#[test]
fn 已更新的软件不再标记() {
    // 场景：另一个入口更新软件并写入新版清单，当天读缓存时去掉该项，保留 aineo 的提示。
    scenario(|home| {
        check(home, false).unwrap();
        let path = home.root.join("apps/demo/aineo.toml");
        let updated = fs::read_to_string(&path).unwrap().replace("v1", "v2");
        fs::write(path, updated).unwrap();
        let report = check(home, false).unwrap();
        assert!(report.apps.is_empty());
        assert_eq!(report.aineo.unwrap().latest, "0.1.10");
    });
}
