use aineo_core::{
    home::Home,
    launch::{Launched, Mode, RunState, launch, status, stop},
    registry::{self, RegisterOptions},
};
use std::{
    fs,
    path::PathBuf,
    thread,
    time::{Duration, Instant},
};
use sysinfo::{Pid, ProcessesToUpdate, System};

const EXE: &str = env!("CARGO_BIN_EXE_aineo-test-app");

fn eventually(mut condition: impl FnMut() -> bool) {
    let start = Instant::now();
    while !condition() {
        assert!(start.elapsed() < Duration::from_secs(5), "等待进程超时");
        thread::sleep(Duration::from_millis(25));
    }
}

struct Demo {
    _tmp: tempfile::TempDir,
    home: Home,
    logs: PathBuf,
}

impl Demo {
    fn new(args: &str, copy: bool) -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let home = Home::new(tmp.path().join("home"));
        let src = tmp.path().join("demo");
        fs::create_dir(&src).unwrap();
        fs::copy(EXE, src.join("demo-entry.exe")).unwrap();
        let app = registry::register(
            &home,
            &src,
            RegisterOptions {
                entry: Some(format!("demo-entry.exe {args}")),
                copy,
                ..Default::default()
            },
        )
        .unwrap();
        Self {
            _tmp: tmp,
            home,
            logs: app.dir.join("logs"),
        }
    }

    fn start(&self) -> u32 {
        let Launched::Detached { pid } = launch(&self.home, "demo", Mode::default()).unwrap()
        else {
            panic!("默认应在后台启动");
        };
        pid
    }

    fn wait(&self) {
        eventually(|| status(&self.home, "demo") == RunState::Stopped);
    }
}

impl Drop for Demo {
    fn drop(&mut self) {
        if matches!(status(&self.home, "demo"), RunState::Running { .. })
            && let Err(error) = stop(&self.home, "demo")
        {
            eprintln!("测试进程停止失败，等待自然退出：{error}");
            self.wait();
        }
    }
}

#[test]
fn 启动后立即返回且输出写进日志() {
    // 场景：启动有旧日志的 exe，睡眠结束前返回，两路输出进入新日志，旧日志仅保留上一份
    let demo = Demo::new("--sleep 3", false);
    fs::create_dir(&demo.logs).unwrap();
    fs::write(demo.logs.join("previous.log"), "更早").unwrap();
    fs::write(demo.logs.join("latest.log"), "上次").unwrap();
    let start = Instant::now();
    let pid = demo.start();
    assert!(start.elapsed() < Duration::from_secs(2));
    eventually(|| {
        fs::read_to_string(demo.logs.join("latest.log"))
            .unwrap()
            .contains("test stderr")
    });
    assert!(
        fs::read_to_string(demo.logs.join("latest.log"))
            .unwrap()
            .contains("cwd=")
    );
    assert_eq!(
        fs::read_to_string(demo.logs.join("previous.log")).unwrap(),
        "上次"
    );
    let record: serde_json::Value =
        serde_json::from_slice(&fs::read(demo.logs.join("run.json")).unwrap()).unwrap();
    assert_eq!(record["pid"], pid);
    assert_eq!(record["program"], "demo-entry.exe");
    assert!(record["started_at"].as_u64().unwrap() > 0);
    demo.wait();
}

#[test]
fn 命令入口在工作目录里带参数执行() {
    // 场景：拷贝登记的入口带空格参数，按清单的相对工作目录执行且参数边界不变
    let demo = Demo::new("run 'my script.py' --exit 0", true);
    demo.start();
    demo.wait();
    let log = fs::read_to_string(demo.logs.join("latest.log")).unwrap();
    let cwd = log.lines().next().unwrap().strip_prefix("cwd=").unwrap();
    assert_eq!(
        fs::canonicalize(cwd).unwrap(),
        demo.home
            .apps_dir()
            .join("demo/app")
            .canonicalize()
            .unwrap()
    );
    assert!(log.contains(r#"args=["run", "my script.py", "--exit", "0"]"#));
}

#[test]
fn 入口文件不存在时报出路径() {
    // 场景：原地登记后删除入口文件，启动失败且错误包含缺失文件的完整路径
    let demo = Demo::new("", false);
    let path = registry::info(&demo.home, "demo")
        .unwrap()
        .manifest
        .run
        .cwd
        .join("demo-entry.exe");
    fs::remove_file(&path).unwrap();
    let error = launch(&demo.home, "demo", Mode::Detached)
        .unwrap_err()
        .to_string();
    assert!(error.contains(&path.display().to_string()), "{error}");
}

#[test]
fn 运行状态随进程退出而变化() {
    // 场景：后台软件自行退出，状态从运行中变成未运行，过期记录被清理
    let demo = Demo::new("--sleep 2", false);
    let pid = demo.start();
    assert!(matches!(status(&demo.home, "demo"), RunState::Running {pid: p, ..} if p == pid));
    demo.wait();
    assert!(!demo.logs.join("run.json").exists());
}

#[test]
fn 停止运行中的软件() {
    // 场景：停止后台软件后进程消失，再次停止提示没有在运行
    let demo = Demo::new("--sleep 4", false);
    let pid = Pid::from_u32(demo.start());
    let start = Instant::now();
    let result = stop(&demo.home, "demo");
    if result.is_err() {
        assert!(demo.logs.join("run.json").exists());
        demo.wait();
    }
    result.unwrap();
    eventually(|| {
        System::new()
            .unwrap()
            .refresh_processes(ProcessesToUpdate::Some(&[pid]), true)
            == 0
    });
    assert!(start.elapsed() < Duration::from_secs(3));
    assert_eq!(status(&demo.home, "demo"), RunState::Stopped);
    assert!(!demo.logs.join("run.json").exists());
    assert!(
        stop(&demo.home, "demo")
            .unwrap_err()
            .to_string()
            .contains("没有在运行")
    );
}

#[test]
fn 未启动过的软件不能停止() {
    // 场景：从未启动的软件没有日志目录，停止时提示未运行且不创建日志目录
    let demo = Demo::new("", false);
    let error = stop(&demo.home, "demo").unwrap_err().to_string();
    assert!(error.contains("没有在运行"), "{error}");
    assert!(!demo.logs.exists());
}

#[test]
fn 同时启动只能成功一次() {
    // 场景：两个调用同时启动同一软件，只能启动一个进程，运行记录指向成功者
    let demo = Demo::new("--sleep 2", false);
    let barrier = std::sync::Barrier::new(2);
    let start = || {
        barrier.wait();
        launch(&demo.home, "demo", Mode::Detached)
    };
    let (first, second) = thread::scope(|s| {
        let first = s.spawn(start);
        let second = start();
        (first.join().unwrap(), second)
    });
    let pid = match (first, second) {
        (Ok(Launched::Detached { pid }), Err(_)) | (Err(_), Ok(Launched::Detached { pid })) => pid,
        other => panic!("并发启动结果错误：{other:?}"),
    };
    assert!(matches!(status(&demo.home, "demo"), RunState::Running {pid: p, ..} if p == pid));
    demo.wait();
}

#[test]
fn 已在运行时不重复启动() {
    // 场景：后台软件运行时，两种启动方式都拒绝重复启动并指出原进程
    let demo = Demo::new("--sleep 3", false);
    let pid = demo.start();
    for mode in [Mode::Detached, Mode::Wait] {
        let error = launch(&demo.home, "demo", mode).unwrap_err().to_string();
        assert!(
            error.contains(&format!("已经在运行（pid {pid}）")),
            "{error}"
        );
    }
    demo.wait();
}

#[test]
fn 启动时间不符时清理过期记录() {
    // 场景：记录里的 PID 存在但启动时间不符，查状态时判为未运行并删除记录
    let demo = Demo::new("", false);
    fs::create_dir(&demo.logs).unwrap();
    let record = demo.logs.join("run.json");
    fs::write(
        &record,
        serde_json::json!({"pid":std::process::id(), "started_at":1, "program":"demo-entry.exe"})
            .to_string(),
    )
    .unwrap();
    assert_eq!(status(&demo.home, "demo"), RunState::Stopped);
    assert!(!record.exists());
}

#[test]
fn 日志目录不能指向外部() {
    // 场景：日志目录链接到外部时，启动和停止都拒绝操作，查状态也不会删除外部记录
    let demo = Demo::new("", false);
    let outside = tempfile::tempdir().unwrap();
    let record = outside.path().join("run.json");
    fs::write(&record, r#"{"pid":1,"started_at":1,"program":"demo"}"#).unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(outside.path(), &demo.logs).unwrap();
    #[cfg(windows)]
    {
        let output = std::process::Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command",
                "New-Item -ItemType Junction -Path $env:TEST_LINK -Target $env:TEST_TARGET -ErrorAction Stop"])
            .env("TEST_LINK", demo.home.apps_dir().join("demo/logs"))
            .env("TEST_TARGET", outside.path())
            .output().unwrap();
        assert!(output.status.success(), "{output:?}");
    }
    assert!(launch(&demo.home, "demo", Mode::Detached).is_err());
    assert_eq!(status(&demo.home, "demo"), RunState::Stopped);
    assert!(stop(&demo.home, "demo").is_err());
    assert!(record.exists());
    assert_eq!(fs::read_dir(outside.path()).unwrap().count(), 1);
}

#[cfg(windows)]
#[test]
fn 能启动path里的cmd脚本() {
    // 场景：只给测试子进程添加临时 PATH，不带扩展名的命令能找到并运行 .cmd
    use std::{env, process::Command};
    if let Some(root) = env::var_os("AINEO_TEST_CMD_HOME") {
        let home = Home::new(root);
        launch(&home, "demo", Mode::Detached).unwrap();
        eventually(|| status(&home, "demo") == RunState::Stopped);
        return;
    }
    let tmp = tempfile::tempdir().unwrap();
    let bin = tmp.path().join("test bin");
    let src = tmp.path().join("demo");
    fs::create_dir(&bin).unwrap();
    fs::create_dir(&src).unwrap();
    fs::write(bin.join("demo-npm.cmd"), "@echo called %1 %2\r\n").unwrap();
    let home = Home::new(tmp.path().join("home"));
    let app = registry::register(
        &home,
        &src,
        RegisterOptions {
            entry: Some("demo-npm run dev".into()),
            ..Default::default()
        },
    )
    .unwrap();
    let path = env::join_paths(
        std::iter::once(bin).chain(env::split_paths(&env::var_os("PATH").unwrap())),
    )
    .unwrap();
    let output = Command::new(env::current_exe().unwrap())
        .args(["--exact", "能启动path里的cmd脚本"])
        .env("AINEO_TEST_CMD_HOME", &home.root)
        .env("PATH", path)
        .env("PATHEXT", ".EXE;.CMD")
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        fs::read_to_string(app.dir.join("logs/latest.log"))
            .unwrap()
            .trim(),
        "called run dev"
    );
}
