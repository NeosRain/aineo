use crate::{
    manifest::Source,
    registry::{Result, check_tree, checked_child, invalid},
};
use std::{env, path::Path, process::Command};

fn git(dir: &Path, args: &[&str]) -> Result<String> {
    let mut cmd = Command::new("git");
    for key in [
        "GIT_DIR",
        "GIT_WORK_TREE",
        "GIT_INDEX_FILE",
        "GIT_OBJECT_DIRECTORY",
        "GIT_COMMON_DIR",
        "GIT_ALTERNATE_OBJECT_DIRECTORIES",
        "GIT_CONFIG_COUNT",
        "GIT_CONFIG_PARAMETERS",
    ] {
        cmd.env_remove(key);
    }
    if args[0] != "clone" {
        cmd.env("GIT_DIR", ".git").env("GIT_WORK_TREE", ".");
    }
    // 令牌只通过子进程环境传递，不写入参数、远端地址或仓库配置。
    if matches!(args[0], "clone" | "pull")
        && let Ok(token) = env::var("GITHUB_TOKEN")
    {
        cmd.env("AINEO_GIT_HEADER", format!("Authorization: Bearer {token}"))
            .arg("--config-env=http.https://github.com/.extraHeader=AINEO_GIT_HEADER");
    }
    cmd.env_remove("GITHUB_TOKEN");
    let output = cmd
        .current_dir(dir)
        .env("GIT_TERMINAL_PROMPT", "0")
        .args([
            "-c",
            "core.hooksPath=/dev/null",
            "-c",
            "core.fsmonitor=false",
        ])
        .args(args)
        .output()
        .map_err(|e| invalid(dir, format!("无法执行 git {}：{e}", args[0])))?;
    if !output.status.success() {
        // Git 的标准错误可能包含带凭据的远端地址。
        return Err(invalid(
            dir,
            format!(
                "git {} 失败（{}），请检查仓库地址、访问权限和本地改动",
                args[0], output.status
            ),
        ));
    }
    String::from_utf8(output.stdout)
        .map(|s| s.trim().to_owned())
        .map_err(|_| invalid(dir, "无法读取 git 输出"))
}

fn revision(payload: &Path, url: String) -> Result<(String, Source)> {
    let rev = git(payload, &["rev-parse", "HEAD"])?;
    let short = rev
        .get(..7)
        .ok_or_else(|| invalid(payload, "无法确定 git 提交"))?
        .to_owned();
    Ok((short, Source::Git { url, rev }))
}

pub(super) fn clone(stage: &Path, repo: &str) -> Result<(String, Source)> {
    let web = env::var("AINEO_GITHUB_WEB").unwrap_or_else(|_| "https://github.com".into());
    if web.contains("://") && web.contains('@') {
        return Err(invalid(stage, "Git 基址不能包含凭据"));
    }
    let url = format!("{}/{repo}", web.trim_end_matches('/'));
    git(
        stage,
        &["clone", "--depth", "1", "--no-local", "--", &url, "app"],
    )?;
    let payload = stage.join("app");
    check_tree(&payload)?;
    revision(&payload, url)
}

pub(super) fn pull(payload: &Path, url: &str) -> Result<(String, Source)> {
    if !check_tree(payload)? || !checked_child(&payload.join(".git"))?.is_some_and(|m| m.is_dir()) {
        return Err(invalid(payload, "本体缺少独立的 .git 目录"));
    }
    for relative in [
        ".git/commondir",
        ".git/objects/info/alternates",
        ".git/objects/info/http-alternates",
    ] {
        let path = payload.join(relative);
        if checked_child(&path)?.is_some() {
            return Err(invalid(&path, "不能使用外部 Git 目录"));
        }
    }
    let keys = git(
        payload,
        &["config", "--file", ".git/config", "--name-only", "--list"],
    )?;
    if keys.lines().any(|key| {
        key == "core.worktree" || key.starts_with("include.") || key.starts_with("includeif.")
    }) {
        return Err(invalid(payload, "Git 配置不能重定向工作树或包含外部配置"));
    }
    if git(payload, &["remote", "get-url", "origin"])? != url {
        return Err(invalid(payload, "git 远端与清单不一致"));
    }
    git(
        payload,
        &["pull", "--ff-only", "--no-recurse-submodules", "origin"],
    )?;
    check_tree(payload)?;
    revision(payload, url.to_owned())
}
