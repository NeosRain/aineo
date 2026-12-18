//! 软件运行日志：读 `apps/<id>/logs/latest.log` 的末尾几行，给 GUI 详情面板和 MCP 用。

use crate::home::Home;
use crate::registry::{self, Result, checked_child, io_error};
use std::fs;

/// 最近一次后台运行的日志末尾 `lines` 行；从没后台运行过时为空。
/// 非 UTF-8 的输出（比如中文 Windows 上的 GBK）按有损方式显示，不报错。
pub fn tail(home: &Home, id: &str, lines: usize) -> Result<Vec<String>> {
    let app = registry::info(home, id)?;
    let logs = app.dir.join("logs");
    if checked_child(&logs)?.is_none() {
        return Ok(Vec::new());
    }
    let latest = logs.join("latest.log");
    if checked_child(&latest)?.is_none() {
        return Ok(Vec::new());
    }
    let bytes = fs::read(&latest).map_err(io_error(&latest))?;
    let text = String::from_utf8_lossy(&bytes);
    let all: Vec<&str> = text.lines().collect();
    let start = all.len().saturating_sub(lines);
    Ok(all[start..].iter().map(|line| line.to_string()).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::{RegisterOptions, register};

    fn demo(root: &std::path::Path) -> Home {
        let home = Home {
            root: root.join("home"),
        };
        fs::create_dir_all(home.apps_dir()).unwrap();
        let src = root.join("demo");
        fs::create_dir(&src).unwrap();
        fs::write(src.join("demo.exe"), b"").unwrap();
        register(&home, &src, RegisterOptions::default()).unwrap();
        home
    }

    #[test]
    fn 读取日志末尾若干行() {
        // 场景：软件后台运行过，读最后 2 行日志，应该得到最后两行原文
        let tmp = tempfile::tempdir().unwrap();
        let home = demo(tmp.path());
        let logs = home.apps_dir().join("demo/logs");
        fs::create_dir(&logs).unwrap();
        fs::write(logs.join("latest.log"), "一\n二\n三\n").unwrap();
        assert_eq!(tail(&home, "demo", 2).unwrap(), ["二", "三"]);
    }

    #[test]
    fn 从没运行过时日志为空() {
        // 场景：软件刚登记、从没后台运行，读日志，应该得到空列表而不是报错
        let tmp = tempfile::tempdir().unwrap();
        let home = demo(tmp.path());
        assert!(tail(&home, "demo", 50).unwrap().is_empty());
    }
}
