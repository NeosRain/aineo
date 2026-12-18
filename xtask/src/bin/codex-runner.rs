//! 派单的后台进程：由 `cargo xtask dispatch` 复制进运行目录，在 Codex 包上下文里无窗口运行。
//! 读同目录的 runner-args.txt 与 prompt.md，跑 codex exec，写 status.txt / codex.log / last-message.md。
#![windows_subsystem = "windows"]

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const PROXY: &str = "http://127.0.0.1:7897";

fn main() {
    let dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_default();
    let code = match run(&dir) {
        Ok(code) => code,
        Err(error) => {
            let _ = fs::write(dir.join("runner-error.txt"), &error);
            -1
        }
    };
    append(&dir.join("status.txt"), &format!("finished exit={code}"));
}

fn run(dir: &Path) -> Result<i32, String> {
    let args = fs::read_to_string(dir.join("runner-args.txt")).map_err(|e| e.to_string())?;
    let lines: Vec<&str> = args.lines().collect();
    let [exe, wt, model, effort, ..] = lines[..] else {
        return Err("runner-args.txt 少行".into());
    };
    let session = lines.get(4).copied().filter(|s| !s.is_empty());
    append(
        &dir.join("status.txt"),
        &format!("running pid={}", std::process::id()),
    );
    let reply = dir.join("last-message.md").to_string_lossy().into_owned();
    let effort = format!("model_reasoning_effort={effort}");
    // unelevated：后台运行时 elevated 沙箱会反复登录独立账户直到被锁（瓶盖校区 2026-11-19 实测）
    let common = [
        "-m",
        model,
        "-c",
        "windows.sandbox=unelevated",
        "-c",
        &effort,
        "--skip-git-repo-check",
    ];
    let mut argv: Vec<&str> = vec!["exec"];
    match session {
        // resume 没有 -C / -s / -o：沿用 cwd，最终回复从日志里取
        Some(id) => {
            argv.extend(["resume", id]);
            argv.extend(common);
            argv.extend(["-c", "sandbox_mode=\"workspace-write\"", "-"]);
        }
        None => {
            argv.extend(common);
            argv.extend(["-C", wt, "-s", "workspace-write", "-o", &reply, "-"]);
        }
    }
    let prompt = fs::read(dir.join("prompt.md")).map_err(|e| e.to_string())?;
    let log = File::create(dir.join("codex.log")).map_err(|e| e.to_string())?;
    let mut command = Command::new(exe);
    command
        .args(&argv)
        .current_dir(wt)
        .stdin(Stdio::piped())
        .stdout(log.try_clone().map_err(|e| e.to_string())?)
        .stderr(log)
        .env("HTTPS_PROXY", PROXY)
        .env("HTTP_PROXY", PROXY)
        .env("ALL_PROXY", PROXY)
        .env("NO_PROXY", "localhost,127.0.0.1");
    no_window(&mut command);
    let mut child = command
        .spawn()
        .map_err(|e| format!("启动 codex 失败：{e}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(&prompt).map_err(|e| e.to_string())?;
    }
    let status = child.wait().map_err(|e| e.to_string())?;
    let text =
        String::from_utf8_lossy(&fs::read(dir.join("codex.log")).unwrap_or_default()).into_owned();
    if let Some(found) = session_id(&text).filter(|found| Some(*found) != session) {
        let sessions: PathBuf = dir.parent().unwrap_or(dir).join("sessions.txt");
        append(&sessions, found);
    }
    if session.is_some() {
        let _ = fs::write(dir.join("last-message.md"), final_message(&text));
    }
    Ok(status.code().unwrap_or(-1))
}

#[cfg(windows)]
fn no_window(command: &mut Command) {
    use std::os::windows::process::CommandExt;
    command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
}

#[cfg(not(windows))]
fn no_window(_: &mut Command) {}

fn append(path: &Path, line: &str) {
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(file, "{line}");
    }
}

fn session_id(log: &str) -> Option<&str> {
    let at = log.find("session id: ")? + "session id: ".len();
    let id = log.get(at..at + 36)?;
    id.bytes()
        .all(|b| b.is_ascii_hexdigit() || b == b'-')
        .then_some(id)
}

/// resume 不支持 -o：最终回复在最后一个「codex」行与「tokens used」之间（stdout、stderr 各印一遍，去重）。
fn final_message(log: &str) -> String {
    let lines: Vec<&str> = log.lines().collect();
    let end = lines
        .iter()
        .rposition(|l| l.trim() == "tokens used")
        .unwrap_or(lines.len());
    let start = lines[..end]
        .iter()
        .rposition(|l| l.trim() == "codex")
        .map_or(0, |i| i + 1);
    let mut block = &lines[start..end];
    let half = block.len() / 2;
    if block.len().is_multiple_of(2) && block[..half] == block[half..] {
        block = &block[..half];
    }
    block.join("\n").trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 续接运行从日志里取出最后一段回复并去重() {
        // 场景：resume 运行结束，日志里同一段回复印了两遍，应该只取一遍最后的回复
        let log = "session id: 0123abcd-0000-0000-0000-000000000000\ncodex\n旧回复\ncodex\n完成\n完成\ntokens used\n12";
        assert_eq!(final_message(log), "完成");
        assert_eq!(
            session_id(log),
            Some("0123abcd-0000-0000-0000-000000000000")
        );
    }
}
