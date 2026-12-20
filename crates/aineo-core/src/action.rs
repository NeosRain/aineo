//! 执行清单声明的一次性操作。两路输出并行排空，分别限长。
use crate::{
    activity,
    home::Home,
    launch,
    manifest::Run,
    registry::{self, Result, invalid, io_error},
    settings::expand,
};
use std::{
    io::{self, Read},
    process::Stdio,
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant},
};

#[derive(Debug, serde::Serialize)]
pub struct ActionOutcome {
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
    pub timed_out: bool,
}

const LIMIT: usize = 64 * 1024;
struct Capture {
    bytes: Arc<Mutex<Vec<u8>>>,
    reader: thread::JoinHandle<io::Result<()>>,
}
impl Capture {
    fn start(mut pipe: impl Read + Send + 'static) -> Self {
        let bytes = Arc::new(Mutex::new(Vec::new()));
        let output = Arc::clone(&bytes);
        let reader = thread::spawn(move || {
            let mut buf = [0; 8192];
            loop {
                let count = pipe.read(&mut buf)?;
                if count == 0 || Arc::strong_count(&output) == 1 {
                    return Ok(());
                }
                let mut data = output
                    .lock()
                    .map_err(|_| io::Error::other("无法锁定输出"))?;
                let remaining = LIMIT - data.len();
                data.extend_from_slice(&buf[..count.min(remaining)]);
            }
        });
        Self { bytes, reader }
    }

    fn finish(self, path: &std::path::Path) -> Result<String> {
        // 后代进程可能仍持有写端。到期时仅取已收集的内容，不能无限等待 EOF。
        if self.reader.is_finished() {
            self.reader
                .join()
                .map_err(|_| invalid(path, "收集操作输出的线程异常"))?
                .map_err(io_error(path))?;
        }
        let bytes = self
            .bytes
            .lock()
            .map_err(|_| invalid(path, "无法锁定输出"))?;
        let mut text = crate::oem::decode(&bytes);
        text.truncate(text.floor_char_boundary(LIMIT));
        Ok(text)
    }
}
pub fn run(home: &Home, id: &str, key: &str) -> Result<ActionOutcome> {
    activity::tracked_outcome(
        home,
        id,
        "run_action",
        key,
        || {
            let app = registry::info(home, id)?;
            let m = app.manifest;
            let action = m
                .action
                .iter()
                .find(|a| a.id == key)
                .ok_or_else(|| invalid(&app.dir, format!("没有操作「{key}」")))?;
            let run = Run {
                cwd: m.run.cwd,
                program: expand(
                    &app.dir,
                    action.program.as_deref().unwrap_or(&m.run.program),
                )?,
                args: action
                    .args
                    .iter()
                    .map(|a| expand(&app.dir, a))
                    .collect::<Result<_>>()?,
            };
            let mut cmd = launch::command(id, &app.dir, &run)?;
            let path = std::path::PathBuf::from(cmd.get_program());
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                cmd.creation_flags(0x08000000);
            }
            let mut child = cmd
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .map_err(io_error(&path))?;
            let start = Instant::now();
            let stdout = Capture::start(child.stdout.take().unwrap());
            let stderr = Capture::start(child.stderr.take().unwrap());
            let limit = Duration::from_secs(action.timeout_secs);
            let (status, timed_out) = loop {
                let status = child.try_wait().map_err(io_error(&path))?;
                if let Some(done) = status
                    && stdout.reader.is_finished()
                    && stderr.reader.is_finished()
                {
                    break (done, false);
                }
                if start.elapsed() >= limit {
                    if let Some(done) = status {
                        break (done, true);
                    }
                    child.kill().map_err(io_error(&path))?;
                    break (child.wait().map_err(io_error(&path))?, true);
                }
                thread::sleep(Duration::from_millis(10));
            };
            Ok(ActionOutcome {
                code: status.code().unwrap_or(-1),
                timed_out,
                stdout: stdout.finish(&path)?,
                stderr: stderr.finish(&path)?,
            })
        },
        |out| {
            if out.timed_out {
                Some("操作超时".into())
            } else if out.code != 0 {
                Some(format!("操作退出码为 {}", out.code))
            } else {
                None
            }
        },
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures::*;
    #[test]
    fn 执行操作返回退出码和输出() {
        // 场景：运行一次程序，返回非零退出码、标准输出和错误
        let command = if cfg!(windows) {
            r#"program="cmd.exe"
args=["/d","/c","echo hello & echo error 1>&2 & exit /b 7"]"#
        } else {
            r#"program="sh"
args=["-c","echo hello; echo error >&2; exit 7"]"#
        };
        let (_tmp, h, _) = app(&format!("[[action]]\nid='test'\nlabel='测试'\n{command}"));
        let out = run(&h, "demo", "test").unwrap();
        assert_eq!(out.code, 7);
        assert_eq!(out.stdout.trim(), "hello");
        assert_eq!(out.stderr.trim(), "error");
        assert!(!out.timed_out);
    }
    #[test]
    fn 两路输出分别截断且不会堵塞() {
        // 场景：两路输出都超过管道容量，各保留前 64 KiB
        let command = if cfg!(windows) {
            r#"program="cmd.exe"
args=["/d","/c","for /L %i in (1,1,2000) do @(echo 1234567890123456789012345678901234567890 & echo 1234567890123456789012345678901234567890 1>&2)"]"#
        } else {
            r#"program="sh"
args=["-c","head -c 80000 /dev/zero; head -c 80000 /dev/zero >&2"]"#
        };
        let (_tmp, h, _) = app(&format!("[[action]]\nid='test'\nlabel='测试'\n{command}"));
        let out = run(&h, "demo", "test").unwrap();
        assert_eq!(out.stdout.len(), 65536);
        assert_eq!(out.stderr.len(), 65536);
    }
    #[test]
    fn 子进程继承输出管道时仍按期返回() {
        // 场景：操作启动一个持有输出管道的短命子进程，操作超时后不能卡在读取输出
        let command = if cfg!(windows) {
            r#"program="powershell.exe"
args=["-NoProfile","-NonInteractive","-Command","& powershell.exe -NoProfile -NonInteractive -Command Start-Sleep 4"]"#
        } else {
            r#"program="sh"
args=["-c","sleep 4; echo done"]"#
        };
        let (_tmp, h, _) = app(&format!(
            "[[action]]\nid='test'\nlabel='测试'\ntimeout_secs=1\n{command}"
        ));
        let start = std::time::Instant::now();
        let out = run(&h, "demo", "test").unwrap();
        let elapsed = start.elapsed();
        // 等测试子进程自然退出，释放临时工作目录。
        thread::sleep(Duration::from_secs(6).saturating_sub(elapsed));
        assert!(out.timed_out);
        assert!(elapsed.as_secs() < 3);
    }
    #[test]
    fn 操作超时被结束() {
        // 场景：操作超时，结束进程并报告超时
        let command = if cfg!(windows) {
            r#"program="cmd.exe"
args=["/d","/c","for /L %i in (1,1,2147483647) do @rem"]"#
        } else {
            r#"program="sleep"
args=["30"]"#
        };
        let (_tmp, h, _) = app(&format!(
            "[[action]]\nid='test'\nlabel='测试'\ntimeout_secs=1\n{command}"
        ));
        let start = std::time::Instant::now();
        assert!(run(&h, "demo", "test").unwrap().timed_out);
        assert!(!crate::activity::recent(&h, 1).unwrap()[0].ok);
        assert!(start.elapsed().as_secs() < 10);
    }
}
