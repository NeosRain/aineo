use super::*;
use crate::{home::Home, registry};
use std::{env, fs, path::Path, process::Command, thread};
use tiny_http::{Response, Server};

const DEMO: &str = r#"id='demo'
name='Demo'
category='AI'
[run]
program='ignored.exe'
cwd='app'
[source]
kind='github-release'
repo='org/tool'
asset='demo.exe'
[[config]]
id='cfg'
path='config/demo.json'
[[setting]]
id='enabled'
label='Enable'
type='bool'
config='cfg'
key='on'
[[toggle]]
id='switch'
label='Switch'
controls=['setting']
setting='enabled'"#;

fn write(dir: &Path, id: &str, text: &str) {
    let folder = dir.join("apps").join(id);
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("aineo.toml"), text).unwrap();
}

#[test]
fn 生成目录索引() {
    // 场景：两份目录清单按 ID 排序，按原始字节计算摘要，拒绝错名、错误来源和非法仓库
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    write(dir, "demo", DEMO);
    write(dir, "abc", &DEMO.replace("demo", "abc"));
    check(dir).unwrap();
    assert!(!dir.join("index.json").exists());
    let index = build(dir).unwrap();
    assert_eq!(index.version, 1);
    assert_eq!(
        index.apps.iter().map(|a| a.id.as_str()).collect::<Vec<_>>(),
        ["abc", "demo"]
    );
    assert_eq!(
        index.apps[1].manifest_sha256,
        "09ffc3831fa7d81837e3a2be4f30348738aeab6d53d936829bd14bb307885c50"
    );
    assert_eq!(index.apps[1].manifest, "apps/demo/aineo.toml");
    assert_eq!(index.apps[1].asset.as_deref(), Some("demo.exe"));
    for bad in [
        DEMO.replace("id='demo'", "id='other'"),
        DEMO.replace("github-release", "copy"),
        DEMO.replace("org/tool", "../tool"),
        DEMO.replace("repo=", "tag='v1'\nrepo="),
    ] {
        write(dir, "demo", &bad);
        assert!(check(dir).unwrap_err().to_string().contains("aineo.toml"));
    }
}

// 子进程隔离本机 HTTP 地址和凭据，避免更改并行测试的环境。
fn scenario(run: impl FnOnce(&Home, &Path)) {
    if let Some(root) = env::var_os("AINEO_CATALOG_TEST_ROOT") {
        let dir = Path::new(&root);
        run(&Home::new(dir.join("home")), dir);
        return;
    }
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    write(dir, "demo", DEMO);
    fs::write(
        dir.join("index.json"),
        serde_json::to_vec(&build(dir).unwrap()).unwrap(),
    )
    .unwrap();
    let server = Server::http("127.0.0.1:0").unwrap();
    let api = format!("http://{}", server.server_addr());
    let release = serde_json::json!({
        "tag_name": "v1",
        "assets": [{
            "name": "demo.exe",
            "browser_download_url": format!("{api}/download"),
            "digest": "sha256:ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        }]
    });
    fs::write(dir.join("release"), release.to_string()).unwrap();
    fs::write(dir.join("download"), "abc").unwrap();
    thread::scope(|scope| {
        scope.spawn(|| {
            let mut count = 0;
            while let Ok(req) = server.recv() {
                if dir.join("offline").exists() {
                    req.respond(Response::empty(503)).unwrap();
                    continue;
                }
                let file = match req.url() {
                    "/index.json" => {
                        count += 1;
                        fs::write(dir.join("count"), count.to_string()).unwrap();
                        "index.json"
                    }
                    "/apps/demo/profiles/a.toml" => "apps/demo/profiles/a.toml",
                    "/apps/demo/aineo.toml" => "apps/demo/aineo.toml",
                    "/repos/org/tool/releases/latest" => "release",
                    "/download" => "download",
                    path => panic!("意外请求 {path}"),
                };
                if file == "release" && !dir.join(file).exists() {
                    req.respond(Response::empty(404)).unwrap();
                    continue;
                }
                req.respond(Response::from_data(fs::read(dir.join(file)).unwrap()))
                    .unwrap();
            }
        });
        let mut cmd = Command::new(env::current_exe().unwrap());
        for key in [
            "HTTP_PROXY",
            "HTTPS_PROXY",
            "ALL_PROXY",
            "http_proxy",
            "https_proxy",
            "all_proxy",
            "GITHUB_TOKEN",
        ] {
            cmd.env_remove(key);
        }
        let result = cmd
            .args(["--exact", thread::current().name().unwrap(), "--nocapture"])
            .env("AINEO_CATALOG_TEST_ROOT", dir)
            .env("AINEO_GITHUB_API", api)
            .env("GIT_ALLOW_PROTOCOL", "file")
            .output();
        server.unblock();
        let out = result.unwrap();
        assert!(
            out.status.success() && String::from_utf8_lossy(&out.stdout).contains("1 passed"),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
    });
}

#[test]
fn 下载与缓存() {
    // 场景：六小时内复用缓存，强制刷新和过期重新请求，离线标注旧缓存，无缓存则报错
    scenario(|home, dir| {
        let count = || fs::read_to_string(dir.join("count")).unwrap();
        assert!(!fetch(home, false).unwrap().stale);
        let cache = home.root.join("cache/catalog.json");
        assert!(cache.is_file());
        assert_eq!(fetch(home, false).unwrap().apps[0].id, "demo");
        assert_eq!(count(), "1");
        fetch(home, true).unwrap();
        assert_eq!(count(), "2");
        fs::File::options()
            .write(true)
            .open(&cache)
            .unwrap()
            .set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(21601))
            .unwrap();
        fetch(home, false).unwrap();
        assert_eq!(count(), "3");
        fs::write(dir.join("offline"), "").unwrap();
        assert!(fetch(home, true).unwrap().stale);
        let mut other: serde_json::Value =
            serde_json::from_slice(&fs::read(&cache).unwrap()).unwrap();
        other["catalog_url"] = serde_json::json!("https://example.org/other");
        fs::write(&cache, other.to_string()).unwrap();
        assert!(fetch(home, false).is_err());
        fs::remove_file(cache).unwrap();
        assert!(fetch(home, false).is_err());
    });
}

#[test]
fn 清单校验不符拒绝安装() {
    // 场景：清单下载后摘要不符，拒绝安装且不残留软件或暂存目录
    scenario(|home, dir| {
        write(dir, "demo", "tampered");
        assert!(
            install(home, "demo")
                .unwrap_err()
                .to_string()
                .to_lowercase()
                .contains("sha256")
        );
        assert!(
            !home.apps_dir().exists() || fs::read_dir(home.apps_dir()).unwrap().next().is_none()
        );
    });
}

#[test]
fn 目录安装保留界面地址() {
    // 场景：软件目录清单声明了界面，安装后本机清单仍提供同一个地址。
    scenario(|home, dir| {
        write(
            dir,
            "demo",
            &format!("{DEMO}\n[ui]\nurl='http://127.0.0.1:18764/'"),
        );
        write_index(dir).unwrap();
        install(home, "demo").unwrap();
        let m = registry::info(home, "demo").unwrap().manifest;
        assert_eq!(m.ui.unwrap().url, "http://127.0.0.1:18764/");
    });
}

#[test]
fn 安装合并接入声明() {
    // 场景：本地模拟 Release 下载，接入声明与来源写入清单，程序入口由安装器确定
    scenario(|home, _| {
        install(home, "demo").unwrap();
        let m = registry::info(home, "demo").unwrap().manifest;
        assert_eq!(m.catalog.as_deref(), Some("demo"));
        assert_eq!(m.setting[0].id, "enabled");
        assert_eq!(m.toggle[0].id, "switch");
        assert_eq!(m.category.as_deref(), Some("AI"));
        assert_eq!(m.run.program, "demo.exe");
        assert_eq!(m.version, "v1");
    });
}

#[test]
fn 本机状态() {
    // 场景：安装前后状态不同，最新标签变化时可更新，查询失败时保留已安装
    scenario(|home, dir| {
        let status = || list(home).unwrap().apps[0].status;
        assert_eq!(status(), Status::Available);
        install(home, "demo").unwrap();
        assert_eq!(status(), Status::Installed);
        fs::write(dir.join("release"), r#"{"tag_name":"v2","assets":[]}"#).unwrap();
        assert_eq!(status(), Status::Updatable);
        fs::write(dir.join("offline"), "").unwrap();
        assert_eq!(status(), Status::Installed);
    });
}

#[test]
fn 安装失败保留原配置() {
    // 场景：已卸载的软件仍有配置，目录安装时上游资产摘要不符，暂存目录清理且原配置不变
    scenario(|home, dir| {
        let config = home.apps_dir().join("demo/config");
        fs::create_dir_all(&config).unwrap();
        fs::write(config.join("demo.json"), "{}").unwrap();
        fs::write(dir.join("download"), "changed").unwrap();
        let error = install(home, "demo").unwrap_err().to_string();
        assert!(error.contains("SHA256"), "{error}");
        assert_eq!(fs::read_to_string(config.join("demo.json")).unwrap(), "{}");
        assert_eq!(fs::read_dir(home.apps_dir()).unwrap().count(), 1);
        assert_eq!(
            fs::read_dir(home.apps_dir().join("demo")).unwrap().count(),
            1
        );
    });
}

#[test]
fn 目录变化后需要重新确认() {
    // 场景：用户确认时的仓库与索引不同，或索引试图指向别处，拒绝安装
    scenario(|home, dir| {
        let error = install_selected(
            home,
            "demo",
            Some((
                "org/other",
                "09ffc3831fa7d81837e3a2be4f30348738aeab6d53d936829bd14bb307885c50",
            )),
        )
        .unwrap_err();
        assert!(error.to_string().contains("重新确认"));
        let path = dir.join("index.json");
        let index = fs::read_to_string(&path)
            .unwrap()
            .replace("apps/demo/aineo.toml", "../other");
        fs::write(&path, index).unwrap();
        assert!(fetch(home, true).is_err());
        assert_eq!(
            fetch(home, false).unwrap().apps[0].manifest,
            "apps/demo/aineo.toml"
        );
        assert!(!home.apps_dir().exists());
    });
}

#[test]
fn 没有发布版本拒绝目录安装() {
    // 场景：上游没有 Release 时，目录安装不回退到 Git 克隆，清理暂存目录
    scenario(|home, dir| {
        fs::remove_file(dir.join("release")).unwrap();
        let error = install(home, "demo").unwrap_err().to_string();
        assert!(error.contains("org/tool 没有可校验的 Release"), "{error}");
        assert!(fs::read_dir(home.apps_dir()).unwrap().next().is_none());
    });
}

const PROFILE: &str = "version=1\napp='demo'\nname='Demo'\ndescription=''";
fn write_profile(dir: &Path) {
    let p = dir.join("apps/demo/profiles");
    fs::create_dir_all(&p).unwrap();
    fs::write(p.join("a.toml"), PROFILE).unwrap();
}
#[test]
fn 索引收录方案() {
    // 场景：方案随索引发布，旧索引可读，拒绝错名和格式错误
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    write(dir, "demo", DEMO);
    write_profile(dir);
    let index = build(dir).unwrap();
    let item = &index.apps[0].profiles[0];
    assert_eq!(item.file, "apps/demo/profiles/a.toml");
    assert_eq!(item.name, "Demo");
    assert_eq!(
        item.sha256,
        "c5939815cddfc1196a1d38adbd9f2a0ff86a6c8f7b7b52d6d856ed4989f987a7"
    );
    let mut old = serde_json::to_value(index).unwrap();
    old["apps"][0].as_object_mut().unwrap().remove("profiles");
    assert!(
        serde_json::from_value::<Index>(old).unwrap().apps[0]
            .profiles
            .is_empty()
    );
    for bad in [PROFILE.replace("demo", "other"), "[".into()] {
        fs::write(dir.join("apps/demo/profiles/a.toml"), bad).unwrap();
        assert!(build(dir).unwrap_err().to_string().contains("a.toml"));
    }
}
#[test]
fn 方案校验不符拒绝() {
    // 场景：已收录的方案可以下载，替换字节后必须拒绝
    scenario(|home, dir| {
        write_profile(dir);
        write_index(dir).unwrap();
        let file = "apps/demo/profiles/a.toml";
        assert_eq!(profile(home, "demo", file).unwrap().name, "Demo");
        fs::write(dir.join(file), "bad").unwrap();
        assert!(
            profile(home, "demo", file)
                .unwrap_err()
                .to_string()
                .contains("SHA256")
        );
    });
}
