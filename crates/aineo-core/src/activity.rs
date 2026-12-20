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

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Record {
    pub time: u64,
    pub actor: String,
    pub action: String,
    pub app: Option<String>,
    pub ok: bool,
    pub detail: String,
    pub error: Option<String>,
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
    let mut record = record.clone();
    if let Some(error) = &mut record.error {
        *error = crate::oem::decode(error.as_bytes());
        if let Some((end, _)) = error.char_indices().nth(300) {
            error.truncate(end);
            error.push('…');
        }
    }
    let mut line =
        serde_json::to_vec(&record).map_err(|e| invalid(&path, format!("无法生成动态：{e}")))?;
    line.push(b'\n');
    // 替换会改变文件本身，锁独立文件，让多个入口的裁剪和追加串行。
    let lock_path = path.with_extension("lock");
    checked_child(&lock_path)?;
    let lock = File::options()
        .create(true)
        .append(true)
        .read(true)
        .open(&lock_path)
        .map_err(io_error(&lock_path))?;
    lock.lock().map_err(io_error(&lock_path))?;
    if checked_child(&path)?.is_some_and(|m| m.len() > 1024 * 1024) {
        let mut data = fs::read(&path).map_err(io_error(&path))?;
        if !data.ends_with(b"\n") {
            data.push(b'\n');
        }
        data.extend(line);
        let start = data
            .iter()
            .enumerate()
            .rev()
            .filter(|(_, b)| **b == b'\n')
            .nth(5000)
            .map_or(0, |(i, _)| i + 1);
        return crate::prefs::atomic_write_bytes(&path, &data[start..]);
    }
    File::options()
        .create(true)
        .append(true)
        .open(&path)
        .and_then(|mut file| file.write_all(&line))
        .map_err(io_error(&path))
}

pub fn recent(home: &Home, limit: usize) -> Result<Vec<Record>> {
    Ok(query(
        home,
        Filter {
            limit,
            ..Default::default()
        },
    )?
    .records)
}

#[derive(Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    #[default]
    All,
    Agent,
    Me,
}

#[derive(Clone, Default, Deserialize)]
pub struct Filter {
    pub app: Option<String>,
    pub source: Source,
    pub failed_only: bool,
    pub limit: usize,
    pub before: Option<(u64, usize)>,
}

#[derive(Default, Serialize)]
pub struct Page {
    pub records: Vec<Record>,
    pub next: Option<(u64, usize)>,
}

pub fn query(home: &Home, filter: Filter) -> Result<Page> {
    let Filter {
        app,
        source,
        failed_only,
        limit,
        before,
    } = filter;
    if limit == 0 || !home.root.try_exists().map_err(io_error(&home.root))? {
        return Ok(Page::default());
    }
    let path = checked_path(home)?;
    let file = match File::open(&path) {
        Ok(file) => file,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Page::default()),
        Err(e) => return Err(io_error(&path)(e)),
    };
    // 只保留最近 limit 条，同一秒内用追加顺序区分。
    let mut records = BTreeMap::new();
    let mut more = false;
    for (index, line) in BufReader::new(file).split(b'\n').enumerate() {
        let line = line.map_err(io_error(&path))?;
        if let Ok(record) = serde_json::from_slice::<Record>(&line) {
            let key = (record.time, index);
            let me = matches!(record.actor.as_str(), "aineo" | "界面" | "命令行" | "托盘");
            if before.is_some_and(|cursor| key >= cursor)
                || (app.is_some() && record.app != app)
                || (failed_only && record.ok)
                || match source {
                    Source::All => false,
                    Source::Agent => me,
                    Source::Me => !me,
                }
            {
                continue;
            }
            records.insert(key, record);
            if records.len() > limit {
                more = true;
                records.pop_first();
            }
        }
    }
    let next = records.keys().next().copied().filter(|_| more);
    Ok(Page {
        records: records.into_values().rev().collect(),
        next,
    })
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

/// CLI 和桌面入口补记尚未在核心内部跟踪的操作，保留原错误类型。
pub fn record_result<T>(home: &Home, id: &str, action: &str, result: Result<T>) -> Result<T> {
    let error = result.as_ref().err().map(ToString::to_string);
    save(home, Some(id), action, "", error)?;
    result
}

/// 登记或安装成功后才知道最终的软件 ID。
pub fn record_app(
    home: &Home,
    id: Option<String>,
    action: &str,
    result: Result<crate::registry::App>,
) -> Result<crate::registry::App> {
    let app = result
        .as_ref()
        .map(|a| a.manifest.id.as_str())
        .ok()
        .or(id.as_deref());
    save(
        home,
        app,
        action,
        "",
        result.as_ref().err().map(ToString::to_string),
    )?;
    result
}

fn save(
    home: &Home,
    id: Option<&str>,
    action: &str,
    target: &str,
    error: Option<String>,
) -> Result<()> {
    let time = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|e| invalid(&home.root, format!("获取动态时间失败：{e}")))?
        .as_secs();
    let record = Record {
        time,
        actor: ACTOR.with_borrow(Clone::clone),
        action: action.into(),
        app: id.map(str::to_owned),
        ok: error.is_none(),
        error,
        detail: target.to_owned(),
    };
    append(home, &record).map_err(|e| {
        let status = record.error.as_deref().unwrap_or("操作已完成");
        invalid(
            &home.root,
            format!(
                "软件「{}」{status}；记录动态失败：{e}",
                id.unwrap_or("未知")
            ),
        )
    })
}

/// 只记录操作对象，不把配置内容、参数或输出写入动态。
pub(crate) fn tracked<T>(
    home: &Home,
    id: &str,
    action: &str,
    target: &str,
    operation: impl FnOnce() -> Result<T>,
) -> Result<T> {
    tracked_outcome(home, id, action, target, operation, |_| None)
}

pub(crate) fn tracked_outcome<T>(
    home: &Home,
    id: &str,
    action: &str,
    target: &str,
    operation: impl FnOnce() -> Result<T>,
    failure: impl FnOnce(&T) -> Option<String>,
) -> Result<T> {
    let result = operation();
    let error = match &result {
        Ok(value) => failure(value),
        Err(e) => Some(e.to_string()),
    };
    save(home, Some(id), action, target, error)?;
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

    #[test]
    fn 失败记录原因() {
        // 场景：旧行缺少 error，随后操作失败，保留旧行并按字符截断原因
        let tmp = tempfile::tempdir().unwrap();
        let h = Home::new(tmp.path());
        fs::write(
            tmp.path().join("activity.jsonl"),
            concat!(
                r#"{"time":1,"actor":"aineo","action":"stop","app":"x","ok":false,"detail":""}"#,
                "\n"
            ),
        )
        .unwrap();
        crate::action::run(&h, "demo", "missing").unwrap_err();
        let rows = recent(&h, 2).unwrap();
        assert!(rows[0].error.as_ref().unwrap().contains("demo"));
        assert_eq!(rows[1].error, None);
        append(
            &h,
            &Record {
                error: Some("错".repeat(301)),
                ok: false,
                ..record(u64::MAX, "stop")
            },
        )
        .unwrap();
        assert_eq!(
            recent(&h, 1).unwrap()[0].error,
            Some("错".repeat(300) + "…")
        );
    }

    #[test]
    fn 筛选与分页() {
        // 场景：同秒混合来源和软件，筛选失败记录后翻页，不重不漏
        let tmp = tempfile::tempdir().unwrap();
        let h = Home::new(tmp.path());
        for (actor, app, action, ok) in [
            ("mcp:a", "demo", "a", false),
            ("界面", "demo", "b", false),
            ("mcp:b", "other", "c", false),
            ("mcp:b", "demo", "d", true),
            ("mcp:b", "demo", "e", false),
        ] {
            append(
                &h,
                &Record {
                    actor: actor.into(),
                    app: Some(app.into()),
                    ok,
                    ..record(1, action)
                },
            )
            .unwrap();
        }
        let mut f = Filter {
            app: Some("demo".into()),
            source: Source::Agent,
            failed_only: true,
            limit: 1,
            before: None,
        };
        let first = query(&h, f.clone()).unwrap();
        assert_eq!(first.records[0].action, "e");
        f.before = Some(first.next.unwrap());
        let second = query(&h, f.clone()).unwrap();
        assert_eq!(second.records[0].action, "a");
        assert_eq!(second.next, None);
        f.before = None;
        f.source = Source::Me;
        let me = query(&h, f).unwrap();
        assert_eq!(me.records[0].action, "b");
        assert_eq!(me.next, None);
    }

    #[test]
    fn 超限裁剪() {
        // 场景：文件超过 1 MiB，再追加后仅保留含最新记录的五千行
        let tmp = tempfile::tempdir().unwrap();
        let h = Home::new(tmp.path());
        let path = tmp.path().join("activity.jsonl");
        let line = serde_json::to_string(&record(1, &"a".repeat(220))).unwrap() + "\n";
        fs::write(&path, line.repeat(5100)).unwrap();
        append(&h, &record(2, "new")).unwrap();
        assert_eq!(fs::read_to_string(path).unwrap().lines().count(), 5000);
        assert_eq!(recent(&h, 1).unwrap()[0].action, "new");
    }

    fn record(time: u64, action: &str) -> Record {
        Record {
            time,
            actor: "mcp".into(),
            action: action.into(),
            app: Some("demo".into()),
            ok: true,
            detail: "成功".into(),
            error: None,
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
