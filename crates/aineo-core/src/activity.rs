//! Agent 对软件的操作动态，每行一条 JSON。
use crate::{
    home::Home,
    registry::{Result, checked_child, invalid, io_error},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{self, BufRead, BufReader, Write},
    path::PathBuf,
};

#[derive(Debug, Serialize, Deserialize)]
pub struct Record {
    pub time: u64,
    pub actor: String,
    pub action: String,
    pub app: Option<String>,
    pub ok: bool,
    pub detail: String,
}

fn checked_path(home: &Home) -> Result<PathBuf> {
    let root = dunce::canonicalize(&home.root).map_err(io_error(&home.root))?;
    let path = root.join("activity.jsonl");
    if checked_child(&path)?.is_some_and(|meta| !meta.is_file()) {
        return Err(invalid(&path, "动态文件必须是普通文件"));
    }
    Ok(path)
}

pub fn append(home: &Home, record: &Record) -> Result<()> {
    fs::create_dir_all(&home.root).map_err(io_error(&home.root))?;
    let path = checked_path(home)?;
    let mut line =
        serde_json::to_vec(record).map_err(|e| invalid(&path, format!("无法生成动态：{e}")))?;
    line.push(b'\n');
    File::options()
        .create(true)
        .append(true)
        .open(&path)
        .and_then(|mut file| file.write_all(&line))
        .map_err(io_error(&path))
}

pub fn recent(home: &Home, limit: usize) -> Result<Vec<Record>> {
    if limit == 0 || !home.root.try_exists().map_err(io_error(&home.root))? {
        return Ok(Vec::new());
    }
    let path = checked_path(home)?;
    let file = match File::open(&path) {
        Ok(file) => file,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(io_error(&path)(e)),
    };
    // 只保留最近 limit 条，同一秒内用追加顺序区分。
    let mut records = BTreeMap::new();
    for (index, line) in BufReader::new(file).split(b'\n').enumerate() {
        let line = line.map_err(io_error(&path))?;
        if let Ok(record) = serde_json::from_slice::<Record>(&line) {
            records.insert((record.time, index), record);
            if records.len() > limit {
                records.pop_first();
            }
        }
    }
    Ok(records.into_values().rev().collect())
}

thread_local! {
    static ACTOR: std::cell::RefCell<String> = std::cell::RefCell::new("aineo".to_owned());
}

/// 在当前阻塞任务内标注调用方，离开作用域后恢复，避免复用线程时串号。
pub fn with_actor<T>(actor: String, operation: impl FnOnce() -> T) -> T {
    struct Restore(String);
    impl Drop for Restore {
        fn drop(&mut self) {
            ACTOR.set(std::mem::take(&mut self.0));
        }
    }
    let _restore = Restore(ACTOR.replace(actor));
    operation()
}

/// 只记录操作对象，不把配置内容、参数或输出写入动态。
pub(crate) fn tracked<T>(
    home: &Home,
    id: &str,
    action: &str,
    target: &str,
    operation: impl FnOnce() -> Result<T>,
) -> Result<T> {
    tracked_outcome(home, id, action, target, operation, |_| true)
}

pub(crate) fn tracked_outcome<T>(
    home: &Home,
    id: &str,
    action: &str,
    target: &str,
    operation: impl FnOnce() -> Result<T>,
    succeeded: impl FnOnce(&T) -> bool,
) -> Result<T> {
    let time = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|e| invalid(&home.root, format!("获取动态时间失败：{e}")))?
        .as_secs();
    let result = operation();
    let record = Record {
        time,
        actor: ACTOR.with_borrow(Clone::clone),
        action: action.into(),
        app: Some(id.to_owned()),
        ok: result.as_ref().is_ok_and(succeeded),
        detail: target.to_owned(),
    };
    if let Err(e) = append(home, &record) {
        let status = match result {
            Ok(_) => "操作已完成".to_string(),
            Err(error) => error.to_string(),
        };
        return Err(invalid(
            &home.root,
            format!("软件「{id}」{status}；记录动态失败：{e}"),
        ));
    }
    result.map_err(|e| {
        if matches!(e, crate::registry::Error::NeedsTakeover) {
            return e;
        }
        invalid(
            &home.apps_dir().join(id),
            format!("软件「{id}」{action} 失败：{e}"),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::home::Home;
    use std::{fs::OpenOptions, io::Write};

    fn record(time: u64, action: &str) -> Record {
        Record {
            time,
            actor: "mcp".into(),
            action: action.into(),
            app: Some("demo".into()),
            ok: true,
            detail: "成功".into(),
        }
    }

    #[test]
    fn 最近动态按时间倒序() {
        // 场景：多次操作后查询最近动态，应按时间倒序返回，同秒后写的在前
        let tmp = tempfile::tempdir().unwrap();
        let home = Home::new(tmp.path().join("home"));
        assert!(recent(&home, 50).unwrap().is_empty());
        append(&home, &record(1, "register_app")).unwrap();
        append(&home, &record(2, "launch_app")).unwrap();
        append(&home, &record(2, "stop_app")).unwrap();
        append(&home, &record(1, "update_app")).unwrap();
        let records = recent(&home, 2).unwrap();
        assert_eq!(records.len(), 2);
        assert_eq!(records[0].action, "stop_app");
        assert_eq!(records[1].action, "launch_app");
        assert!(recent(&home, 0).unwrap().is_empty());
    }

    #[test]
    fn 动态文件有坏行时跳过() {
        // 场景：两条动态间混有破损 JSON 和无效字节，读取时应跳过坏行并保留两条动态
        let tmp = tempfile::tempdir().unwrap();
        let home = Home::new(tmp.path());
        append(&home, &record(1, "launch_app")).unwrap();
        OpenOptions::new()
            .append(true)
            .open(tmp.path().join("activity.jsonl"))
            .unwrap()
            .write_all(b"{\n\xff\n")
            .unwrap();
        append(&home, &record(2, "stop_app")).unwrap();
        let records = recent(&home, 2).unwrap();
        assert_eq!(records.len(), 2);
        assert_eq!(records[0].time, 2);
        assert_eq!(records[1].time, 1);
    }
}
