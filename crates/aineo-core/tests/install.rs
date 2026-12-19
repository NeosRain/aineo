use aineo_core::{
    home::Home,
    install::{InstallOptions, UpdateOutcome, install, update},
    manifest::Source,
    registry::{self, RegisterOptions},
};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{
    env, fs,
    io::{Cursor, Write},
    path::Path,
    process::Command,
    thread,
};
use tiny_http::{Response, Server};
use zip::{ZipWriter, write::SimpleFileOptions};

// 每个场景在独立进程中设置地址，不改并行测试的环境，也不继承真实凭据。
fn scenario(run: impl FnOnce(&Home)) {
    isolated(false, run)
}

fn isolated(with_git: bool, run: impl FnOnce(&Home)) {
    if let Some(root) = env::var_os("AINEO_TEST_ROOT") {
        run(&Home::new(root));
        return;
    }
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let server = Server::http("127.0.0.1:0").unwrap();
    let api = format!("http://{}", server.server_addr());
    let nonce = server.server_addr().to_ip().unwrap().port().to_string();
    // 本机 git:// 传输既能验证浅克隆，也不依赖 Windows 沙箱中无法启动的 sh。
    let mut web = root.display().to_string();
    let mut daemon = (with_git && cfg!(windows)).then(|| {
        let port = std::net::TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        web = format!("git://127.0.0.1:{port}");
        let exec = Command::new("git").arg("--exec-path").output().unwrap();
        let bin = String::from_utf8(exec.stdout).unwrap();
        Command::new(Path::new(bin.trim()).join(format!("git-daemon{}", env::consts::EXE_SUFFIX)))
            .current_dir(root)
            .args([
                "--export-all",
                "--listen=127.0.0.1",
                &format!("--port={port}"),
                &format!("--base-path={}", root.display()),
            ])
            .arg(root)
            .spawn()
            .unwrap()
    });
    thread::scope(|scope| {
        scope.spawn(|| {
            while let Ok(req) = server.recv() {
                if !req.headers().iter().any(|h| {
                    h.field.equiv("Authorization") && h.value.as_str() == format!("Bearer {nonce}")
                }) {
                    req.respond(Response::empty(401)).unwrap();
                    continue;
                }
                let file = match req.url() {
                    "/repos/org/My_Tool/releases/latest" => root.join("release"),
                    "/download" => root.join("download"),
                    path => panic!("意外请求 {path}"),
                };
                if file.exists() {
                    req.respond(Response::from_data(fs::read(file).unwrap()))
                        .unwrap();
                } else {
                    req.respond(Response::empty(404)).unwrap();
                }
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
        ] {
            cmd.env_remove(key);
        }
        let output = cmd
            .args(["--exact", thread::current().name().unwrap(), "--nocapture"])
            .env("AINEO_TEST_ROOT", root)
            .env("AINEO_GITHUB_API", api)
            .env("GITHUB_TOKEN", &nonce)
            .env("AINEO_GITHUB_WEB", web)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", root.join("empty"))
            .env("GIT_ALLOW_PROTOCOL", "git:file")
            .output();
        server.unblock();
        if let Some(child) = daemon.as_mut() {
            child.kill().unwrap();
            child.wait().unwrap();
        }
        let out = output.unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(String::from_utf8_lossy(&out.stdout).contains("1 passed"));
    });
}

fn zip(files: &[(&str, &str)]) -> Vec<u8> {
    let mut archive = ZipWriter::new(Cursor::new(vec![]));
    for (name, body) in files {
        archive
            .start_file(name, SimpleFileOptions::default())
            .unwrap();
        archive.write_all(body.as_bytes()).unwrap();
    }
    archive.finish().unwrap().into_inner()
}

fn release(home: &Home, tag: &str, names: &[&str], bytes: &[u8], verified: bool) {
    let url = format!("{}/download", env::var("AINEO_GITHUB_API").unwrap());
    let digest = verified.then(|| format!("sha256:{}", hex::encode(Sha256::digest(bytes))));
    let assets: Vec<_> = names
        .iter()
        .map(|name| json!({"name":name,"browser_download_url":url,"digest":digest}))
        .collect();
    fs::write(
        home.root.join("release"),
        json!({"tag_name":tag,"assets":assets}).to_string(),
    )
    .unwrap();
    fs::write(home.root.join("download"), bytes).unwrap();
}

const SPEC: &str = "org/My_Tool";
fn empty(home: &Home) {
    assert!(registry::scan(home).apps.is_empty());
    if home.apps_dir().exists() {
        assert!(fs::read_dir(home.apps_dir()).unwrap().next().is_none());
    }
}
fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .current_dir(dir)
        .args([
            "-c",
            "user.name=fixture",
            "-c",
            "user.email=test@example.invalid",
        ])
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}
fn repo(home: &Home) {
    let root = &home.root;
    git(root, &["init", "--bare", "-b", "main", "org/My_Tool"]);
    fs::create_dir(root.join("seed")).unwrap();
    commit(home, "one");
}
fn commit(home: &Home, content: &str) {
    let seed = home.root.join("seed");
    fs::write(seed.join("main.py"), content).unwrap();
    git(
        &home.root,
        &[
            "--git-dir=org/My_Tool",
            "--work-tree=seed",
            "add",
            "main.py",
        ],
    );
    git(
        &home.root,
        &[
            "--git-dir=org/My_Tool",
            "--work-tree=seed",
            "commit",
            "-m",
            content,
        ],
    );
}
fn entry() -> InstallOptions {
    InstallOptions {
        entry: Some("python main.py 'a b'".into()),
        ..Default::default()
    }
}
fn configured(home: &Home) {
    release(home, "v1", &["demo.exe"], b"one", true);
    let app = install(home, SPEC, Default::default()).unwrap();
    fs::create_dir(app.dir.join("config")).unwrap();
    fs::write(app.dir.join("config/user"), b"mine").unwrap();
}

#[test]
fn 只有一个zip时下载校验解压并登记() {
    // 场景：17，最新 Release 有一个 Windows zip，安装后展平目录并登记校验值
    scenario(|h| {
        release(
            h,
            "v1",
            &["Windows.zip"],
            &zip(&[("dist/tool.exe", "body"), ("dist/lib/a", "data")]),
            true,
        );
        let app = install(h, "https://github.com/org/My_Tool", Default::default()).unwrap();
        assert_eq!(fs::read(app.dir.join("app/tool.exe")).unwrap(), b"body");
        assert_eq!(fs::read(app.dir.join("app/lib/a")).unwrap(), b"data");
        let m = registry::info(h, "my-tool").unwrap().manifest;
        assert_eq!(m.version, "v1");
        assert_eq!(m.source.kind(), "github-release");
        match m.source {
            Source::GithubRelease {
                repo,
                tag,
                asset,
                sha256,
                verified,
            } => {
                assert_eq!(repo, "org/My_Tool");
                assert_eq!(tag, "v1");
                assert_eq!(asset, "Windows.zip");
                assert_eq!(sha256.len(), 64);
                assert!(verified);
            }
            _ => panic!("来源错误"),
        }
        assert_eq!(registry::scan(h).apps.len(), 1);
    });
}
#[test]
fn 校验不一致时中止且不留痕迹() {
    // 场景：18，内容被替换，即使传入 --no-verify 也必须中止并清理
    scenario(|h| {
        release(h, "v1", &["tool.exe"], b"good", true);
        fs::write(h.root.join("download"), b"bad").unwrap();
        for no_verify in [false, true] {
            let e = install(
                h,
                SPEC,
                InstallOptions {
                    no_verify,
                    ..Default::default()
                },
            )
            .unwrap_err();
            assert!(e.to_string().contains("不一致"), "{e}");
            empty(h);
        }
    });
}
#[test]
fn 没有校验值时需要明确跳过() {
    // 场景：19，没有 digest 时默认拒绝，明确跳过才登记为未校验
    scenario(|h| {
        release(h, "v1", &["tool.exe"], b"one", false);
        assert!(
            install(h, SPEC, Default::default())
                .unwrap_err()
                .to_string()
                .contains("--no-verify")
        );
        empty(h);
        let app = install(
            h,
            SPEC,
            InstallOptions {
                no_verify: true,
                ..Default::default()
            },
        )
        .unwrap();
        assert!(
            matches!(app.manifest.source,Source::GithubRelease{verified:false,sha256,..} if sha256.is_empty())
        );
    });
}
#[test]
fn 多个候选时要求指定资产() {
    // 场景：20，筛选后仍有多个候选，提示全部名称和 --asset，显式选择后安装
    scenario(|h| {
        release(
            h,
            "v1",
            &["windows.zip", "win.exe", "Win-portable.exe"],
            b"body",
            true,
        );
        let e = install(h, SPEC, Default::default())
            .unwrap_err()
            .to_string();
        for word in ["windows.zip", "win.exe", "Win-portable.exe", "--asset"] {
            assert!(e.contains(word), "{e}");
        }
        empty(h);
        let app = install(
            h,
            "github.com/org/My_Tool",
            InstallOptions {
                asset: Some("Win-portable.exe".into()),
                id: Some("other".into()),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(app.manifest.id, "other");
        assert_eq!(app.manifest.run.program, "Win-portable.exe");
        release(h, "v1", &["linux.zip", "Win.exe"], b"body", true);
        assert_eq!(
            install(h, SPEC, Default::default())
                .unwrap()
                .manifest
                .run
                .program,
            "Win.exe"
        );
    });
}
#[test]
fn 只有安装程序时提示不支持() {
    // 场景：21，只有安装程序时拒绝安装，即使明确指定也不能安装
    scenario(|h| {
        for name in ["Setup.exe", "tool.msi", "app-INSTALLER.EXE"] {
            release(h, "v1", &[name], b"", true);
            for asset in [None, Some(name.into())] {
                assert!(
                    install(
                        h,
                        SPEC,
                        InstallOptions {
                            asset,
                            ..Default::default()
                        }
                    )
                    .unwrap_err()
                    .to_string()
                    .contains("这个软件只提供安装程序，aineo 暂不支持")
                );
            }
        }
        empty(h);
    });
}
#[test]
fn 没有release时clone并要求入口() {
    // 场景：22，404 时克隆，未指定入口则清理，给出入口后成功登记
    isolated(true, |h| {
        repo(h);
        let e = install(h, SPEC, Default::default()).unwrap_err();
        assert!(e.to_string().contains("--entry"), "{e}");
        empty(h);
        let app = install(h, SPEC, entry()).unwrap();
        assert_eq!(fs::read(app.dir.join("app/main.py")).unwrap(), b"one");
        assert_eq!(app.manifest.run.args, ["main.py", "a b"]);
        assert_eq!(app.manifest.run.cwd, Path::new("app"));
        assert!(
            matches!(app.manifest.source,Source::Git{rev,..} if rev.len()==40 && rev.starts_with(&app.manifest.version) && app.manifest.version.len()==7)
        );
    });
}
#[test]
fn 按自带清单或唯一exe确定入口() {
    // 场景：23，自带清单的入口优先于参数，否则从唯一 exe 推断入口
    scenario(|h| {
        let text =
            "name='软件'\ndescription='说明'\n[run]\nprogram='start.exe'\nargs=['ok']\ncwd='bin'";
        release(
            h,
            "v1",
            &["tool.zip"],
            &zip(&[("aineo.toml", text), ("bin/start.exe", "")]),
            true,
        );
        let m = install(h, SPEC, entry()).unwrap().manifest;
        assert_eq!(m.name, "软件");
        assert_eq!(m.description, "说明");
        assert_eq!(m.run.program, "start.exe");
        assert_eq!(m.run.args, ["ok"]);
        assert_eq!(m.run.cwd, Path::new("app/bin"));
        registry::uninstall(h, "my-tool", true).unwrap();
        release(h, "v2", &["tool.EXE"], b"two", true);
        let app = install(h, SPEC, Default::default()).unwrap();
        assert_eq!(app.manifest.run.program, "tool.EXE");
        assert_eq!(fs::read(app.dir.join("app/tool.EXE")).unwrap(), b"two");
    });
}
#[test]
fn 压缩包路径逃逸时拒绝安装() {
    // 场景：24，任一条目越界就拒绝整个压缩包，不能丢弃危险条目后继续
    scenario(|h| {
        for name in [
            "../outside",
            "/abs",
            "C:/disk",
            r"..\escape",
            "a/../../bad",
            "safe:stream",
            "dir/.. /bad",
        ] {
            release(
                h,
                "v1",
                &["tool.zip"],
                &zip(&[("good.exe", ""), (name, "bad")]),
                true,
            );
            let e = install(h, SPEC, entry()).unwrap_err();
            assert!(e.to_string().contains("路径"), "{name}: {e}");
            empty(h);
        }
    });
}
#[test]
fn release来源更新替换本体保留配置() {
    // 场景：25，已最新不操作，校验失败保留旧版，新版成功替换且配置不动
    scenario(|h| {
        configured(h);
        assert_eq!(update(h, "my-tool").unwrap(), UpdateOutcome::UpToDate);
        let dir = h.apps_dir().join("my-tool");
        release(h, "v2", &["new.exe"], b"abc", true);
        fs::write(h.root.join("download"), b"bad").unwrap();
        assert!(update(h, "my-tool").is_err());
        assert_eq!(fs::read(dir.join("app/demo.exe")).unwrap(), b"one");
        assert_eq!(registry::info(h, "my-tool").unwrap().manifest.version, "v1");
        fs::write(h.root.join("download"), b"abc").unwrap();
        assert_eq!(
            update(h, "my-tool").unwrap(),
            UpdateOutcome::Updated {
                from: "v1".into(),
                to: "v2".into()
            }
        );
        assert_eq!(fs::read(dir.join("app/new.exe")).unwrap(), b"abc");
        assert!(!dir.join("app/demo.exe").exists());
        assert_eq!(fs::read(dir.join("config/user")).unwrap(), b"mine");
        let m = registry::info(h, "my-tool").unwrap().manifest;
        assert_eq!(m.version, "v2");
        assert_eq!(m.run.program, "new.exe");
        assert!(
            matches!(m.source,Source::GithubRelease{asset,tag,sha256,verified:true,..} if asset=="new.exe" && tag=="v2" && sha256=="ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")
        );
        assert_eq!(update(h, "my-tool").unwrap(), UpdateOutcome::UpToDate);
    });
}
#[test]
fn git来源更新拉取新提交() {
    // 场景：26，拉取裸仓库的快进提交，更新版本且保留配置
    isolated(true, |h| {
        repo(h);
        let app = install(h, SPEC, entry()).unwrap();
        fs::create_dir(app.dir.join("config")).unwrap();
        fs::write(app.dir.join("config/user"), "mine").unwrap();
        commit(h, "two");
        let result = update(h, "my-tool").unwrap();
        let m = registry::info(h, "my-tool").unwrap().manifest;
        assert_ne!(m.version, app.manifest.version);
        assert_eq!(
            result,
            UpdateOutcome::Updated {
                from: app.manifest.version,
                to: m.version.clone()
            }
        );
        assert_ne!(m.source, app.manifest.source);
        assert_eq!(fs::read(app.dir.join("app/main.py")).unwrap(), b"two");
        assert_eq!(fs::read(app.dir.join("config/user")).unwrap(), b"mine");
        assert_eq!(update(h, "my-tool").unwrap(), UpdateOutcome::UpToDate);
    });
}
#[test]
fn 原地登记的软件不能更新() {
    // 场景：27，原地登记与拷贝登记分别提示不由 aineo 更新
    let tmp = tempfile::tempdir().unwrap();
    let src = tmp.path().join("demo");
    fs::create_dir(&src).unwrap();
    fs::write(src.join("demo.exe"), "").unwrap();
    let h = Home::new(tmp.path().join("home"));
    for (copy, kind) in [(false, "原地"), (true, "拷贝")] {
        registry::register(
            &h,
            &src,
            RegisterOptions {
                copy,
                ..Default::default()
            },
        )
        .unwrap();
        assert!(
            update(&h, "demo")
                .unwrap_err()
                .to_string()
                .contains(&format!("{kind}登记的软件不由 aineo 更新"))
        );
        registry::uninstall(&h, "demo", true).unwrap();
    }
}
#[test]
fn 卸载安装来的软件保留配置() {
    // 场景：28，默认卸载保留配置，明确 purge 时删除整个软件文件夹
    scenario(|h| {
        for purge in [false, true] {
            configured(h);
            registry::uninstall(h, "my-tool", purge).unwrap();
            let dir = h.apps_dir().join("my-tool");
            assert!(!dir.join("app").exists());
            assert!(!dir.join("aineo.toml").exists());
            if purge {
                assert!(!dir.exists());
            } else {
                assert_eq!(fs::read(dir.join("config/user")).unwrap(), b"mine");
                fs::remove_dir_all(dir).unwrap();
            }
        }
    });
}
#[test]
fn 重装时接上保留的配置() {
    // 场景：29，只有 config 时可重装，含其他文件时拒绝覆盖
    scenario(|h| {
        configured(h);
        registry::uninstall(h, "my-tool", false).unwrap();
        let dir = h.apps_dir().join("my-tool");
        fs::write(dir.join("data"), "old").unwrap();
        assert!(install(h, SPEC, Default::default()).is_err());
        assert_eq!(fs::read(dir.join("data")).unwrap(), b"old");
        fs::remove_file(dir.join("data")).unwrap();
        release(h, "v2", &["new.exe"], b"new", true);
        install(h, SPEC, Default::default()).unwrap();
        assert_eq!(fs::read(dir.join("config/user")).unwrap(), b"mine");
        assert_eq!(fs::read(dir.join("app/new.exe")).unwrap(), b"new");
        assert_eq!(registry::info(h, "my-tool").unwrap().manifest.version, "v2");
    });
}
#[test]
fn 暂存目录不参与扫描且不会被覆盖() {
    // 场景：已有暂存目录时，扫描忽略它，安装不能接管或删除它
    scenario(|h| {
        let dir = h.apps_dir().join(".staging-my-tool");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("aineo.toml"), "busy").unwrap();
        fs::create_dir(h.apps_dir().join("broken")).unwrap();
        fs::write(h.apps_dir().join("broken/aineo.toml"), "bad").unwrap();
        let scan = registry::scan(h);
        assert_eq!(scan.errors.len(), 1);
        assert_eq!(scan.errors[0].folder, "broken");
        release(h, "v1", &["tool.exe"], b"new", true);
        assert!(install(h, SPEC, Default::default()).is_err());
        assert_eq!(fs::read(dir.join("aineo.toml")).unwrap(), b"busy");
    });
}

#[test]
fn 不接受越界的入口和资产名() {
    // 场景：远端清单指定外部工作目录、程序或资产名时，不能把路径带入软件文件夹
    scenario(|h| {
        for (program, cwd) in [
            ("../bad", "."),
            ("normal", "../outside"),
            ("normal", r"C:\outside"),
            (r"\outside", "."),
        ] {
            let text = format!("[run]\nprogram='{program}'\ncwd='{cwd}'");
            release(h, "v1", &["app.zip"], &zip(&[("aineo.toml", &text)]), true);
            assert!(install(h, SPEC, entry()).is_err());
            empty(h);
        }
        release(h, "v1", &["../bad.exe"], b"one", true);
        assert!(install(h, SPEC, entry()).is_err());
        empty(h);
        for spec in ["../x", "org/..", "org/name/extra", "user@host/repo"] {
            assert!(install(h, spec, entry()).is_err());
            empty(h);
        }
    });
}

#[test]
fn 更新时不能沿用跳过校验且保留手动入口() {
    // 场景：首次明确跳过校验，更新仍要求摘要，下载成功后继续使用手动指定的入口
    scenario(|h| {
        release(h, "v1", &["app.zip"], &zip(&[("main.py", "one")]), false);
        install(
            h,
            SPEC,
            InstallOptions {
                no_verify: true,
                ..entry()
            },
        )
        .unwrap();
        release(h, "v2", &["app.zip"], &zip(&[("main.py", "two")]), false);
        assert!(update(h, "my-tool").is_err());
        release(h, "v2", &["app.zip"], &zip(&[("main.py", "two")]), true);
        update(h, "my-tool").unwrap();
        let m = registry::info(h, "my-tool").unwrap().manifest;
        assert_eq!(m.run.program, "python");
        assert_eq!(m.run.args, ["main.py", "a b"]);
        assert!(matches!(
            m.source,
            Source::GithubRelease { verified: true, .. }
        ));
    });
}

#[test]
fn 安装和重装拒绝目录联接() {
    // 场景：apps、软件文件夹或保留的 config 指向外部目录时，拒绝安装且原文件不动
    scenario(|h| {
        release(h, "v1", &["demo.exe"], b"one", true);
        let outside = h.root.join("outside");
        fs::create_dir(&outside).unwrap();
        for link in [
            h.apps_dir(),
            h.apps_dir().join("my-tool"),
            h.apps_dir().join("my-tool/config"),
        ] {
            fs::create_dir_all(link.parent().unwrap()).unwrap();
            #[cfg(windows)]
            assert!(Command::new("powershell.exe").args(["-NoProfile","-NonInteractive","-Command",
                "New-Item -ItemType Junction -Path $env:TEST_LINK -Target $env:TEST_TARGET -ErrorAction Stop"])
                .env("TEST_LINK",&link).env("TEST_TARGET",&outside).status().unwrap().success());
            #[cfg(unix)]
            std::os::unix::fs::symlink(&outside, &link).unwrap();
            assert!(install(h, SPEC, Default::default()).is_err());
            assert!(fs::read_dir(&outside).unwrap().next().is_none());
            #[cfg(windows)]
            fs::remove_dir(&link).unwrap();
            #[cfg(unix)]
            fs::remove_file(&link).unwrap();
        }
    });
}

#[cfg(windows)]
#[test]
fn 清单被占用时回滚本体() {
    // 场景：Windows 锁住清单导致最后一步无法替换时，旧版仍可读取且暂存目录已清理
    use std::os::windows::fs::OpenOptionsExt;
    scenario(|h| {
        configured(h);
        release(h, "v2", &["new.exe"], b"two", true);
        let dir = h.apps_dir().join("my-tool");
        let _lock = fs::OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(dir.join("aineo.toml"))
            .unwrap();
        let error = update(h, "my-tool").unwrap_err();
        assert!(error.to_string().contains("改名失败"), "{error}");
        assert_eq!(fs::read(dir.join("app/demo.exe")).unwrap(), b"one");
        assert_eq!(fs::read(dir.join("config/user")).unwrap(), b"mine");
        assert_eq!(registry::info(h, "my-tool").unwrap().manifest.version, "v1");
        assert!(!h.apps_dir().join(".staging-my-tool").exists());
    });
}

#[test]
fn 压缩包拒绝符号链接但接受当前目录前缀() {
    // 场景：拒绝含链接的压缩包，正常的 ./ 相对路径仍可展平
    scenario(|h| {
        let mut archive = ZipWriter::new(Cursor::new(vec![]));
        archive
            .add_symlink("link", "../outside", SimpleFileOptions::default())
            .unwrap();
        let bytes = archive.finish().unwrap().into_inner();
        release(h, "v1", &["app.zip"], &bytes, true);
        let err = install(h, SPEC, entry()).unwrap_err();
        assert!(err.to_string().contains("路径"), "{err}");
        empty(h);
        release(
            h,
            "v1",
            &["app.zip"],
            &zip(&[("./dist/demo.exe", "one")]),
            true,
        );
        let app = install(h, SPEC, Default::default()).unwrap();
        assert_eq!(fs::read(app.dir.join("app/demo.exe")).unwrap(), b"one");
    });
}

#[test]
fn git更新不能被重定向到外部工作树() {
    // 场景：本地 git 配置试图将工作树改到本体之外，更新应拒绝且不改动外部文件
    isolated(true, |h| {
        repo(h);
        let app = install(h, SPEC, entry()).unwrap();
        let outside = h.root.join("outside");
        fs::create_dir(&outside).unwrap();
        fs::write(outside.join("main.py"), "one").unwrap();
        git(
            &app.dir.join("app"),
            &["config", "core.worktree", outside.to_str().unwrap()],
        );
        commit(h, "two");
        assert!(update(h, "my-tool").is_err());
        assert_eq!(fs::read(outside.join("main.py")).unwrap(), b"one");
        assert_eq!(fs::read(app.dir.join("app/main.py")).unwrap(), b"one");
    });
}

#[test]
fn github安装自动填主页() {
    // 场景：安装 GitHub Release 后，磁盘清单记录仓库主页
    scenario(|h| {
        release(h, "v1", &["demo.exe"], b"one", true);
        install(h, "org/My_Tool", Default::default()).unwrap();
        assert_eq!(
            registry::info(h, "my-tool")
                .unwrap()
                .manifest
                .homepage
                .as_deref(),
            Some("https://github.com/org/My_Tool")
        );
    });
}
