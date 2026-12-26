//! 同一个软件的普通调用方和计划任务共用进程表，权限和可见信息不同。
use super::*;
use crate::fixtures::{BASE, app};
use std::{cell::Cell, fs};

#[derive(Clone, Copy)]
pub enum Response {
    Run,
    Failed,
    Silent,
    WrongId,
    Concurrent,
    Denied,
}

pub struct Machine {
    _tmp: tempfile::TempDir,
    pub home: Home,
    pub dir: PathBuf,
    pub running: Cell<bool>,
    pub worker: Cell<bool>,
    pub elevated: Cell<bool>,
    pub response: Cell<Response>,
    in_task: Cell<bool>,
}

impl Machine {
    pub fn new() -> Self {
        let (tmp, home, dir) = app("");
        fs::create_dir(dir.join("logs")).unwrap();
        fs::write(dir.join("migration.lock"), []).unwrap();
        fs::write(dir.join("app/demo.exe"), []).unwrap();
        let m = Self {
            _tmp: tmp,
            home,
            dir,
            running: Cell::new(false),
            worker: Cell::new(false),
            elevated: Cell::new(false),
            response: Cell::new(Response::Run),
            in_task: Cell::new(false),
        };
        m.manifest(&[], "");
        m.record(true, true);
        m
    }
    pub fn manifest(&self, args: &[&str], extra: &str) {
        let base = BASE.replace("[run]", &format!("[run]\nargs={args:?}"));
        fs::write(
            self.dir.join("aineo.toml"),
            format!(
                r#"{base}
[[toggle]]
id="power"
label="运行"
controls=["process","autostart"]
autostart={{aineo="demo"}}
{extra}
"#
            ),
        )
        .unwrap();
    }
    pub fn record(&self, admin: bool, enabled: bool) {
        fs::write(self.dir.join("autostart.json"),serde_json::json!({
            "enabled":enabled, "task":{"old_name":"demo","old_xml":"旧任务","new_name":r"\aineo\demo","admin":admin,"enabled":true}
        }).to_string()).unwrap();
    }
    pub fn run_record(&self, pid: u32, started_at: u64) {
        fs::write(
            self.dir.join("logs/run.json"),
            serde_json::json!({
                "pid":pid, "started_at":started_at, "program":"demo.exe"
            })
            .to_string(),
        )
        .unwrap();
    }
    pub fn enabled(&self) -> bool {
        serde_json::from_slice::<serde_json::Value>(
            &fs::read(self.dir.join("autostart.json")).unwrap(),
        )
        .unwrap()["enabled"]
            .as_bool()
            .unwrap()
    }
    pub fn switch(&self, on: bool) -> Result<ToggleView> {
        set(&self.home, self, "demo", "power", on)
    }
    pub fn state(&self) -> &'static str {
        settings::describe_with_host(&self.home, self, "demo")
            .unwrap()
            .toggles[0]
            .state
    }
    pub fn login(&self) -> Result<()> {
        assert!(!self.in_task.replace(true), "任务不能递归触发");
        let result = autostart_with(&self.home, self, "demo");
        self.in_task.set(false);
        result
    }
}

impl Host for Machine {
    fn processes(&self, exe: &Path) -> Result<Vec<Candidate>> {
        let worker = exe.ends_with("worker.exe");
        let running = if worker { &self.worker } else { &self.running };
        if !running.get() {
            return Ok(vec![]);
        }
        let visible = self.in_task.get() || !self.elevated.get();
        Ok(vec![Candidate {
            pid: if worker { 44 } else { 42 },
            started_at: 100,
            args: visible.then(|| vec!["-m".into(), "demo".into()]),
            has_exe: visible,
            cwd: Some(self.dir.join("app")),
        }])
    }
    fn started_at(&self, pid: u32) -> Result<Option<u64>> {
        Ok((pid == 42 && self.running.get()).then_some(100))
    }
    fn kill(&self, pid: u32) -> Result<()> {
        if self.in_task.get() && matches!(self.response.get(), Response::Denied) {
            return Err(invalid(&self.dir, "任务侧拒绝访问"));
        }
        if !self.in_task.get() && self.elevated.get() {
            return Err(invalid(&self.dir, "普通权限拒绝访问"));
        }
        match pid {
            42 => self.running.set(false),
            44 => self.worker.set(false),
            _ => panic!("误停其他进程"),
        }
        Ok(())
    }
    fn can_change_task(&self, _: &str) -> Result<bool> {
        Ok(false)
    }
    fn enabled(&self, _: &Autostart) -> Result<bool> {
        Ok(true)
    }
    fn enable(&self, _: &Autostart, _: bool, _: &str) -> Result<()> {
        panic!("不能改计划任务")
    }
    fn task(&self, name: &str, run: bool) -> Result<()> {
        assert_eq!(name, r"\aineo\demo");
        assert!(run);
        match self.response.get() {
            Response::Failed => Err(invalid(&self.dir, "无法触发")),
            Response::Silent => Ok(()),
            Response::WrongId => {
                let path = self.dir.join("logs/result.json");
                let mut other: serde_json::Value =
                    serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
                other["id"] = (!other["id"].as_u64().unwrap()).into();
                other["result"] = serde_json::json!({"Ok":{"pid":null}});
                fs::write(path, other.to_string()).unwrap();
                Ok(())
            }
            Response::Concurrent => {
                self.response.set(Response::Run);
                let error = crate::launch::stop_with_host(&self.home, self, "demo").unwrap_err();
                assert!(error.to_string().contains("正在处理启停请求"), "{error}");
                // 任务此时仍能取得迁移锁，并通过查询运行记录取得启动锁。
                let _migration = migrate::lock(&self.dir)?;
                assert!(
                    crate::launch::try_status_with_host(&self.home, self, "demo")?.is_running()
                );
                drop(_migration);
                self.login()
            }
            _ => {
                // 触发成功不代表任务执行成功，调用方只能从结果文件取错误。
                if let Err(e) = self.login() {
                    eprintln!("任务退出：{e}");
                }
                Ok(())
            }
        }
    }
    fn launch(&self, home: &Home, id: &str) -> Result<()> {
        crate::launch::launch_with_host(home, self, id).map(|_| ())
    }
    fn launch_direct(&self, _: &Home, _: &App) -> Result<Option<u32>> {
        self.elevated.set(self.in_task.get());
        self.running.set(true);
        self.run_record(42, 100);
        Ok(Some(42))
    }
}
