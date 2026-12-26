//! 调用方只持有本软件的请求锁。交接锁仅保护文件的取走、发布和清理，不跨启停或等待。
use super::{check_file, lock_file, logs_dir, stop_direct};
use crate::{
    home::Home,
    manifest::Control,
    migrate,
    prefs::atomic_write_bytes,
    registry::{App, Result, checked_child, invalid, io_error},
    toggle::{self, Host},
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    fs::{self, File},
    hash::{BuildHasher, RandomState},
    path::{Path, PathBuf},
    time::{Duration, Instant, SystemTime},
};

#[cfg(not(test))]
const TIMEOUT: Duration = Duration::from_secs(15);
#[cfg(test)]
const TIMEOUT: Duration = Duration::from_millis(100);

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Action {
    Start,
    Stop,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    id: u64,
    time: u64,
    action: Action,
    toggle: Option<String>,
}

#[derive(Serialize, Deserialize)]
pub(crate) struct Outcome {
    pub pid: Option<u32>,
}

#[derive(Serialize, Deserialize)]
struct Reply {
    id: u64,
    // None 表示调用方仍在等，超时后删除，迟到的任务不再写回。
    result: Option<std::result::Result<Outcome, String>>,
}

struct Files {
    request: PathBuf,
    reply: PathBuf,
    lock: PathBuf,
}

impl Files {
    fn new(logs: &Path) -> Self {
        Self {
            request: logs.join("request.json"),
            reply: logs.join("result.json"),
            lock: logs.join("exchange.lock"),
        }
    }
    fn lock(&self) -> Result<File> {
        let file = lock_file(&self.lock)?;
        file.lock().map_err(io_error(&self.lock))?;
        Ok(file)
    }
    fn cleanup(&self) -> Result<()> {
        let _guard = self.lock()?;
        let request = remove(&self.request);
        let reply = remove(&self.reply);
        match (request, reply) {
            (Err(a), Err(b)) => Err(invalid(&self.request, format!("{a}；{b}"))),
            (a, b) => a.and(b),
        }
    }
}

fn remove(path: &Path) -> Result<()> {
    if check_file(path)? {
        fs::remove_file(path).map_err(io_error(path))?;
    }
    Ok(())
}

fn read<T: DeserializeOwned>(path: &Path) -> Result<T> {
    serde_json::from_slice(&fs::read(path).map_err(io_error(path))?)
        .map_err(|e| invalid(path, format!("无法读取启停数据：{e}")))
}

fn write(path: &Path, data: &impl Serialize) -> Result<()> {
    check_file(path)?;
    let bytes =
        serde_json::to_vec(data).map_err(|e| invalid(path, format!("无法生成启停数据：{e}")))?;
    atomic_write_bytes(path, &bytes)
}

fn now(path: &Path) -> Result<u64> {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|time| time.as_secs())
        .map_err(|e| invalid(path, format!("无法获取请求时间：{e}")))
}

/// None 表示由调用方沿用直接启停路径。
pub(crate) fn send(
    app: &App,
    host: &dyn Host,
    action: Action,
    toggle: Option<&str>,
) -> Result<Option<Outcome>> {
    let Some(task) = migrate::admin_task(app)? else {
        return Ok(None);
    };
    let logs = logs_dir(app)?;
    let path = logs.join("request.lock");
    let caller = lock_file(&path)?;
    caller.try_lock().map_err(|e| {
        invalid(
            &path,
            format!("软件「{}」正在处理启停请求或无法加锁：{e}", app.manifest.id),
        )
    })?;
    let files = Files::new(&logs);
    let id = RandomState::new().hash_one(SystemTime::now());
    let request = Request {
        id,
        time: now(&files.request)?,
        action,
        toggle: toggle.map(str::to_owned),
    };
    let result = (|| {
        {
            let _guard = files.lock()?;
            write(&files.reply, &Reply { id, result: None })?;
            write(&files.request, &request)?;
        }
        host.task(&task, true)
            .map_err(|e| invalid(&files.request, format!("无法触发计划任务「{task}」：{e}")))?;
        let deadline = Instant::now() + TIMEOUT;
        loop {
            {
                // Windows 上读取时撞见替换文件会被拒绝访问，读结果也要持有交接锁。
                let _guard = files.lock()?;
                if check_file(&files.reply)? {
                    let reply: Reply = read(&files.reply)?;
                    if reply.id == id
                        && let Some(result) = reply.result
                    {
                        return result.map(Some).map_err(|e| invalid(&files.reply, e));
                    }
                }
            }
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err(invalid(
                    &files.request,
                    format!("等待计划任务「{task}」回应超时"),
                ));
            }
            std::thread::sleep(remaining.min(Duration::from_millis(50)));
        }
    })();
    match (result, files.cleanup()) {
        (Err(e), Err(cleanup)) => Err(invalid(&logs, format!("{e}；清理启停文件失败：{cleanup}"))),
        (_, Err(e)) => Err(e),
        (result, Ok(())) => result,
    }
}

pub(crate) fn receive(home: &Home, host: &dyn Host, app: &App) -> Result<bool> {
    let logs = app.dir.join("logs");
    if migrate::admin_task(app)?.is_none() || checked_child(&logs)?.is_none() {
        return Ok(false);
    }
    let files = Files::new(&logs);
    let request: Request = {
        let _guard = files.lock()?;
        if !check_file(&files.request)? {
            return Ok(false);
        }
        let request = read(&files.request);
        remove(&files.request)?;
        let request: Request = request?;
        if now(&files.request)?
            .checked_sub(request.time)
            .is_none_or(|age| age > 30)
        {
            if check_file(&files.reply)? && read::<Reply>(&files.reply)?.id == request.id {
                remove(&files.reply)?;
            }
            return Ok(false);
        }
        request
    };
    let id = request.id;
    let result = execute(home, host, app, request);
    let _guard = files.lock()?;
    if check_file(&files.reply)? && read::<Reply>(&files.reply)?.id == id {
        write(
            &files.reply,
            &Reply {
                id,
                result: Some(result.map_err(|e| e.to_string())),
            },
        )?;
    } else {
        // 超时或调用方已退出，仍向任务返回执行错误。
        result?;
    }
    Ok(true)
}

fn execute(home: &Home, host: &dyn Host, app: &App, request: Request) -> Result<Outcome> {
    if let Some(key) = request.toggle {
        let t = app
            .manifest
            .toggle
            .iter()
            .find(|t| t.id == key && t.controls.contains(&Control::Process))
            .ok_or_else(|| {
                invalid(
                    &app.dir,
                    format!("软件「{}」没有进程开关「{key}」", app.manifest.id),
                )
            })?;
        toggle::process_direct(
            home,
            host,
            app,
            t,
            matches!(request.action, Action::Start),
            true,
        )?;
        return Ok(Outcome { pid: None });
    }
    match request.action {
        Action::Start => host.launch_direct(home, app).map(|pid| Outcome { pid }),
        Action::Stop => stop_direct(app, host, true).map(|()| Outcome { pid: None }),
    }
}
