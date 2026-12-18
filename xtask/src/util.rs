//! 工作流共用：git 调用、仓库定位、参数解析、本地时间。

use std::path::{Path, PathBuf};
use std::process::Command;

pub type Res<T = ()> = Result<T, String>;

pub fn git(cwd: &Path, args: &[&str]) -> Res<String> {
    let out = Command::new("git")
        .args(args)
        .current_dir(cwd)
        .output()
        .map_err(|e| format!("启动 git 失败：{e}"))?;
    if !out.status.success() {
        return Err(format!(
            "git {} 失败：{}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// 运行命令并把输出直接接到终端；失败即返回错误。
pub fn run(cwd: &Path, program: &str, args: &[&str]) -> Res {
    println!("$ {program} {}", args.join(" "));
    let status = Command::new(program)
        .args(args)
        .current_dir(cwd)
        .status()
        .map_err(|e| format!("启动 {program} 失败：{e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!(
            "失败（{status}），已停下：{program} {}",
            args.join(" ")
        ))
    }
}

pub fn repo_root() -> Res<PathBuf> {
    let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
    Ok(PathBuf::from(
        git(&cwd, &["rev-parse", "--show-toplevel"])?.trim(),
    ))
}

/// 所有工作树共享的主目录（.git 所在处）。
pub fn main_root(root: &Path) -> Res<PathBuf> {
    let common = git(
        root,
        &["rev-parse", "--path-format=absolute", "--git-common-dir"],
    )?;
    PathBuf::from(common.trim())
        .parent()
        .map(Path::to_path_buf)
        .ok_or_else(|| "找不到主目录".to_string())
}

/// 变更 ID：小写字母、数字、连字符，3–61 个字符。
pub fn change_id(args: &[String]) -> Res<String> {
    let id = args
        .iter()
        .find(|a| !a.starts_with('-'))
        .ok_or("缺变更 ID")?;
    let valid = (3..=61).contains(&id.len())
        && id.bytes().next().is_some_and(|b| b.is_ascii_alphanumeric())
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
    if valid {
        Ok(id.clone())
    } else {
        Err(format!("变更 ID 只能用小写字母、数字、连字符：{id}"))
    }
}

pub fn flag(args: &[String], name: &str) -> bool {
    args.iter().any(|a| a == name)
}

pub fn value(args: &[String], name: &str) -> Option<String> {
    let at = args.iter().position(|a| a == name)?;
    args.get(at + 1).cloned()
}

pub fn worktree(main: &Path, id: &str) -> Res<PathBuf> {
    let wt = main.join("work").join(format!("ch-{id}"));
    if !wt.exists() {
        let branch = format!("ai/{id}");
        let path = wt.to_string_lossy().into_owned();
        // 上次中途失败会留下分支但没有工作树：直接接上，不重建
        if git(main, &["branch", "--list", &branch])?.trim().is_empty() {
            git(main, &["worktree", "add", "-b", &branch, &path, "main"])?;
        } else {
            git(main, &["worktree", "add", &path, &branch])?;
        }
    }
    Ok(wt)
}

pub fn worktree_command(args: &[String]) -> Res {
    let id = change_id(args)?;
    let main = main_root(&repo_root()?)?;
    println!("{}", worktree(&main, &id)?.display());
    Ok(())
}

pub struct Clock {
    /// 20261218T153000，用作运行目录名
    pub stamp: String,
    /// 2026-12-18，用作归档目录前缀
    pub date: String,
}

/// 本地时间。借 git 取「现在 + 时区」，免得为了时区引入依赖。
pub fn now(cwd: &Path) -> Res<Clock> {
    let ident = git(
        cwd,
        &[
            "-c",
            "user.name=x",
            "-c",
            "user.email=x",
            "var",
            "GIT_COMMITTER_IDENT",
        ],
    )?;
    let mut parts = ident.split_whitespace().rev();
    let offset = parts.next().ok_or("git 时间格式不对")?;
    let secs: i64 = parts
        .next()
        .and_then(|s| s.parse().ok())
        .ok_or("git 时间格式不对")?;
    Ok(clock_at(secs + offset_secs(offset)?))
}

fn offset_secs(offset: &str) -> Res<i64> {
    let (sign, digits) = offset.split_at(1);
    let hours: i64 = digits
        .get(..2)
        .and_then(|s| s.parse().ok())
        .ok_or("时区格式不对")?;
    let minutes: i64 = digits
        .get(2..4)
        .and_then(|s| s.parse().ok())
        .ok_or("时区格式不对")?;
    let secs = hours * 3600 + minutes * 60;
    Ok(if sign == "-" { -secs } else { secs })
}

fn clock_at(local: i64) -> Clock {
    let (y, m, d) = civil(local.div_euclid(86_400));
    let s = local.rem_euclid(86_400);
    Clock {
        stamp: format!(
            "{y:04}{m:02}{d:02}T{:02}{:02}{:02}",
            s / 3600,
            s % 3600 / 60,
            s % 60
        ),
        date: format!("{y:04}-{m:02}-{d:02}"),
    }
}

/// 1970-01-01 起的天数 → 年月日（Howard Hinnant 的 civil_from_days）。
fn civil(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 东八区时间换算成本地日期和运行目录名() {
        // 场景：git 给出 UTC 秒数和 +0800，换算本地时间，应该得到北京时间的日期与时间戳
        let clock = clock_at(1_766_016_000 + offset_secs("+0800").unwrap());
        assert_eq!(clock.date, "2025-12-18");
        assert_eq!(clock.stamp, "20251218T080000");
    }

    #[test]
    fn 变更id只收小写字母数字连字符() {
        // 场景：派单或合入时给了变更 ID，大写或带空格的 ID 应该被拒绝
        assert!(change_id(&["scan-apps".into()]).is_ok());
        assert!(change_id(&["Scan_Apps".into()]).is_err());
    }
}
