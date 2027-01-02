use super::{Home, Item, Project, Result, checked_child, find, invalid, io_error, project};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Component, Path},
};

/// 只有显式的 CLI 请求会运行外部工具。命令和参数分开传递，不把查询拼进 shell。
fn external(tool: &str, args: &[&str], query: &str) -> Result<String> {
    let name = Path::new(tool);
    let query = query.trim();
    if query.is_empty() || query.starts_with('-') || query.contains(['\r', '\n']) {
        return Err(invalid(name, "请输入有效的查询词"));
    }
    let exe = which::which(tool)
        .map_err(|_| invalid(name, format!("未找到 {tool}，请检查本机安装和 PATH")))?;
    let mut command = std::process::Command::new(exe);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let output = command
        .env("PYTHONUTF8", "1")
        .args(args)
        .arg(query)
        .output()
        .map_err(io_error(name))?;
    if !output.status.success() {
        return Err(invalid(
            name,
            format!(
                "查询失败（{}）：{}",
                output.status,
                String::from_utf8_lossy(&output.stderr).trim()
            ),
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

pub fn history(home: &Home, id: &str, query: &str) -> Result<String> {
    let board = super::super::load(home)?;
    let p = project(&board, id)?;
    let path = p
        .path
        .to_str()
        .ok_or_else(|| invalid(&p.path, "项目路径编码无效"))?;
    external("agent-history", &["search", "--project", path, "--"], query)
}

pub fn viking(query: &str) -> Result<serde_json::Value> {
    let result = external(
        "ov",
        &["-o", "json", "find", "--uri", "viking://resources/neoflow"],
        query,
    )?;
    // ov 0.6 默认会在 JSON 前回显本次命令，关闭 echo_command 后只有结果。
    let body = result
        .strip_prefix("cmd: ")
        .and_then(|echo| echo.split_once('\n'))
        .map_or(result.as_str(), |(_, json)| json);
    serde_json::from_str(body).map_err(|e| invalid(Path::new("ov"), format!("结果解析失败：{e}")))
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Version {
    pub digest: String,
    pub commit: String,
    pub checkpoint: String,
    pub modified: bool,
}

fn digest(p: &Project, source: &str) -> Result<Option<String>> {
    let mut path = p.path.clone();
    if source.contains([':', '\0'])
        || source.starts_with('/')
        || source
            .split('/')
            .any(|s| s.is_empty() || s == "." || s == ".." || s.eq_ignore_ascii_case(".git"))
    {
        return Err(invalid(&path, "请提供项目内有效的源码相对路径"));
    }
    if checked_child(&path)?.is_none() {
        return Ok(None);
    }
    for part in Path::new(source).components() {
        let Component::Normal(name) = part else {
            return Err(invalid(&path, "源码路径越界"));
        };
        path.push(name);
        if checked_child(&path)?.is_none() {
            return Ok(None);
        }
    }
    let metadata = fs::metadata(&path).map_err(io_error(&path))?;
    if !metadata.is_file() || metadata.len() > 16 * 1024 * 1024 {
        return Err(invalid(&path, "请选择 16 MiB 内的源码文件"));
    }
    let bytes = fs::read(&path).map_err(io_error(&path))?;
    Ok(Some(hex::encode(Sha256::digest(bytes))))
}

fn git(p: &Project, args: &[&str], source: &str) -> Result<String> {
    let Some(mut command) = p.local_git()? else {
        return Ok(String::new());
    };
    command.arg("--literal-pathspecs").args(args).arg("--");
    if !source.is_empty() {
        command.arg(source);
    }
    let result = command.output().map_err(io_error(&p.path))?;
    if !result.status.success() {
        return Err(invalid(
            &p.path,
            "无法读取本地 Git 记录，请核对项目目录和仓库状态",
        ));
    }
    Ok(String::from_utf8_lossy(&result.stdout).trim().to_owned())
}

pub(super) fn snapshot(p: &Project, source: &str) -> Result<Version> {
    if source.is_empty() {
        return Ok(Version::default());
    }
    let digest = digest(p, source)?.ok_or_else(|| invalid(&p.path, "找不到指定源码文件"))?;
    let history = git(
        p,
        &[
            "log",
            "-1",
            "--no-show-signature",
            "--no-notes",
            "--format=%H%n%(trailers:key=Entire-Checkpoint,valueonly)",
            "--ignore-missing",
            "HEAD",
        ],
        source,
    )?;
    let mut lines = history.lines();
    let commit = lines.next().unwrap_or_default().to_owned();
    let checkpoint = lines.next().unwrap_or_default().trim().to_owned();
    let modified = commit.is_empty()
        || !git(
            p,
            &["status", "--porcelain", "--ignore-submodules=all"],
            source,
        )?
        .is_empty();
    Ok(Version {
        digest,
        commit,
        checkpoint,
        modified,
    })
}

pub(super) fn state(p: &Project, item: &Item) -> Result<String> {
    if item.draft.source.is_empty() {
        return Ok("待定位源码".into());
    }
    let status = match digest(p, &item.draft.source)? {
        None => "原件已缺失",
        Some(value) if value != item.version.digest => "原件已变化",
        Some(_) if !item.version.commit.is_empty() && !has_commit(p, &item.version.commit)? => {
            "来源提交已缺失"
        }
        Some(_) => "原件一致",
    };
    Ok(status.into())
}

fn has_commit(p: &Project, commit: &str) -> Result<bool> {
    if !matches!(commit.len(), 40 | 64) || !commit.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(invalid(&p.path, "来源提交编号无效"));
    }
    Ok(git(
        p,
        &[
            "log",
            "--no-walk",
            "--no-show-signature",
            "--no-notes",
            "--format=%H",
            "--ignore-missing",
            commit,
        ],
        "",
    )? == commit)
}

/// 由 Git 读取提交和 Entire 的 trailer，原对话留在本机历史工具中。
pub fn trace(home: &Home, id: &str) -> Result<String> {
    let item = find(home, id)?;
    let board = super::super::load(home)?;
    let p = project(&board, &item.draft.project)?;
    if !item.draft.source.is_empty() {
        digest(p, &item.draft.source)?;
    }
    git(
        p,
        &[
            "log",
            "-12",
            "--no-show-signature",
            "--no-notes",
            "--format=%cs %h %s%n%(trailers:key=Entire-Checkpoint)",
            "--ignore-missing",
            "HEAD",
        ],
        &item.draft.source,
    )
}
