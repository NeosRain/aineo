//! 合入：提交工作树 → 合并最新 main → 门禁 → 合入 main → 归档规格 → 删工作树 → 推送。
//! 只在主目录（main）运行；任何一步失败就停，交给人处理。

use crate::util::{Res, change_id, flag, git, main_root, now, repo_root, run as sh, value};
use std::process::Command;

const TRAILER: &str = "\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>";

pub fn run(args: &[String]) -> Res {
    let id = change_id(args)?;
    let message = value(args, "-m").ok_or("缺提交说明：-m \"类型(范围): 中文说明\"")?;
    let main = main_root(&repo_root()?)?;
    let wt = main.join("work").join(format!("ch-{id}"));
    if !wt.exists() {
        return Err(format!("没有工作树：{}", wt.display()));
    }
    if git(&main, &["rev-parse", "--abbrev-ref", "HEAD"])?.trim() != "main"
        || !git(&main, &["status", "--porcelain", "--untracked-files=no"])?
            .trim()
            .is_empty()
    {
        return Err("主目录不在 main 或有未提交改动，先处理".into());
    }
    if !git(&wt, &["status", "--porcelain"])?.trim().is_empty() {
        sh(&wt, "git", &["add", "-A"])?;
        sh(
            &wt,
            "git",
            &["commit", "-q", "-m", &format!("{message}{TRAILER}")],
        )?;
    }
    let main_commit = git(&main, &["rev-parse", "HEAD"])?.trim().to_string();
    sh(&wt, "git", &["merge", "-q", "--no-edit", &main_commit])?;
    sh(&wt, "cargo", &["xtask", "gate"])?;
    if git(&main, &["rev-parse", "HEAD"])?.trim() != main_commit {
        return Err("门禁期间 main 已更新，请重新运行 land".into());
    }
    let branch = format!("ai/{id}");
    sh(
        &main,
        "git",
        &[
            "merge",
            "--no-ff",
            "-q",
            &branch,
            "-m",
            &format!("merge: {id}{TRAILER}"),
        ],
    )?;
    let spec = main.join("openspec").join("changes").join(&id);
    if !flag(args, "--keep-spec") && spec.exists() {
        let archived = format!("openspec/changes/archive/{}-{id}", now(&main)?.date);
        sh(
            &main,
            "git",
            &["mv", &format!("openspec/changes/{id}"), &archived],
        )?;
        sh(
            &main,
            "git",
            &["commit", "-q", "-m", &format!("docs: 归档 {id}{TRAILER}")],
        )?;
    }
    // 合入后工作树即无用：删掉，分支保留（要用再 cargo xtask worktree 重建）
    let path = wt.to_string_lossy().into_owned();
    let _ = sh(&main, "git", &["worktree", "remove", "--force", &path]);
    if !flag(args, "--no-push") && git(&main, &["remote", "get-url", "origin"]).is_ok() {
        let pushed = Command::new("git")
            .args(["push", "origin", "main"])
            .current_dir(&main)
            .env("GCM_INTERACTIVE", "never")
            .env("GIT_TERMINAL_PROMPT", "0")
            .status()
            .is_ok_and(|s| s.success());
        if !pushed {
            println!("！推送失败（网络），已合入本地 main，稍后重推");
        }
    }
    println!("LANDED {id}");
    Ok(())
}
