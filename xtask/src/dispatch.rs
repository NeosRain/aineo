//! 派单：开工作树 → 预取依赖 → 拼提示词 → 在 Codex 桌面版的包上下文里无窗口启动 codex-runner。
//! 为什么绕这一圈：SSH 里直接跑 Codex 没有包身份，命令全失败（瓶盖校区 2026-11 踩过）。

use crate::util::{
    Res, change_id, flag, git, main_root, now, repo_root, run as sh, value, worktree,
};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const PACKAGE: &str = "OpenAI.Codex_2p2nqsd0c76g0";
const MODEL: &str = "gpt-6.3-astra";
const RESUME_PROMPT: &str = "上一轮在半路中断了（额度用完或进程被打断），你的改动都还在工作树里。如果规格 openspec/changes/{id}/tasks.md 末尾有新增的设计回答或审查意见，先读最新那一节；没有就直接在已有改动上把规格做完，不要停下来提问。完成后照旧给出中文交付报告。";

fn run_dir_base(main: &Path, id: &str) -> PathBuf {
    main.join("work").join("ai-runs").join(id)
}

pub fn run(args: &[String]) -> Res {
    if !cfg!(windows) {
        return Err("派单目前只支持 Windows 上的 Codex 桌面版".into());
    }
    let id = change_id(args)?;
    let effort = value(args, "--effort").unwrap_or_else(|| "medium".into());
    if !["low", "medium", "high"].contains(&effort.as_str()) {
        return Err(format!("--effort 只能是 low / medium / high：{effort}"));
    }
    let model = value(args, "--model").unwrap_or_else(|| MODEL.into());
    let main = main_root(&repo_root()?)?;
    let spec = format!("openspec/changes/{id}");
    // 工作树从 main 切出：规格必须先提交，否则 Codex 看不到
    for name in ["proposal.md", "tasks.md"] {
        git(
            &main,
            &["ls-files", "--error-unmatch", &format!("{spec}/{name}")],
        )
        .map_err(|_| format!("规格 {spec}/{name} 不存在或还没提交到 main"))?;
    }
    let wt = worktree(&main, &id)?;
    // Codex 沙箱不能联网：依赖由派单方先拉好
    sh(&wt, "cargo", &["fetch"])?;
    // 新工作树没有 node_modules：从本机 pnpm 仓库装好，沙箱里才能构建和测前端
    if wt.join("apps/desktop/package.json").is_file() {
        let pnpm = ["--dir", "apps/desktop", "install", "--frozen-lockfile"];
        if cfg!(windows) {
            let mut args = vec!["/C", "pnpm"];
            args.extend(pnpm);
            sh(&wt, "cmd", &args)?;
        } else {
            sh(&wt, "pnpm", &pnpm)?;
        }
    }
    sh(
        &main,
        "cargo",
        &["build", "-q", "-p", "xtask", "--bin", "codex-runner"],
    )?;

    let base = run_dir_base(&main, &id);
    let out = base.join(now(&main)?.stamp);
    fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let session = if flag(args, "--resume") {
        let text = fs::read_to_string(base.join("sessions.txt")).unwrap_or_default();
        let last = text
            .split_whitespace()
            .last()
            .ok_or("没有可续接的 Codex 会话")?;
        Some(last.to_string())
    } else {
        None
    };
    let prompt = match &session {
        Some(_) => RESUME_PROMPT.replace("{id}", &id),
        None => build_prompt(&main, &id)?,
    };
    write(&out.join("prompt.md"), &prompt)?;
    write(&out.join("status.txt"), "queued 启动中\n")?;
    let lines = [
        codex_exe()?,
        wt.to_string_lossy().into_owned(),
        model,
        effort,
        session.unwrap_or_default(),
    ];
    write(&out.join("runner-args.txt"), &lines.join("\n"))?;
    // 复制一份再启动：之后重新构建 xtask 不会碰到正在运行的 exe
    let runner = out.join("codex-runner.exe");
    let built = main.join("target").join("debug").join("codex-runner.exe");
    fs::copy(&built, &runner).map_err(|e| format!("复制 {} 失败：{e}", built.display()))?;
    let launch = format!(
        "Invoke-CommandInDesktopPackage -PackageFamilyName {PACKAGE} -AppId App -Command '{}'",
        runner.display()
    );
    let ok = Command::new("powershell")
        .args(["-NoProfile", "-Command", &launch])
        .status()
        .is_ok_and(|s| s.success());
    if !ok {
        write(&out.join("status.txt"), "failed 后台启动失败\n")?;
        return Err("在 Codex 包上下文里启动失败".into());
    }
    println!("{}", out.display());
    Ok(())
}

fn build_prompt(main: &Path, id: &str) -> Res<String> {
    let spec = main.join("openspec").join("changes").join(id);
    let mut prompt = read(&main.join("ai").join("prompts").join("implement.md"))?;
    prompt.push_str(&format!("\n# 本次变更：{id}\n"));
    for name in ["proposal.md", "design.md", "tasks.md"] {
        let path = spec.join(name);
        if path.exists() {
            prompt.push_str(&format!("\n## {name}\n\n{}", read(&path)?));
        }
    }
    Ok(prompt)
}

fn codex_exe() -> Res<String> {
    if let Ok(exe) = std::env::var("CODEX_EXE") {
        return Ok(exe);
    }
    let out = Command::new("powershell")
        .args([
            "-NoProfile",
            "-Command",
            "(Get-AppxPackage OpenAI.Codex).InstallLocation",
        ])
        .output()
        .map_err(|e| e.to_string())?;
    let exe = Path::new(String::from_utf8_lossy(&out.stdout).trim())
        .join("app")
        .join("resources")
        .join("codex.exe");
    if exe.is_file() {
        Ok(exe.to_string_lossy().into_owned())
    } else {
        Err("找不到 Codex 桌面版的 codex.exe；可用环境变量 CODEX_EXE 指定".into())
    }
}

/// 不带 ID：每个变更最近一次运行的最后一行；带 ID：那次运行的全部状态行。
pub fn status(args: &[String]) -> Res {
    let main = main_root(&repo_root()?)?;
    let root = main.join("work").join("ai-runs");
    let ids: Vec<String> = match change_id(args) {
        Ok(id) => vec![id],
        Err(_) => list(&root),
    };
    for id in &ids {
        let Some(latest) = list(&root.join(id)).pop() else {
            continue;
        };
        let dir = root.join(id).join(&latest);
        let text = fs::read_to_string(dir.join("status.txt")).unwrap_or_default();
        if args.is_empty() {
            println!(
                "{id}\t{latest}\t{}",
                text.lines().last().unwrap_or("（无状态）")
            );
        } else {
            println!("{}\n{text}", dir.display());
        }
    }
    Ok(())
}

fn list(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().is_dir())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

fn read(path: &Path) -> Res<String> {
    fs::read_to_string(path).map_err(|e| format!("读 {} 失败：{e}", path.display()))
}

fn write(path: &Path, text: &str) -> Res {
    fs::write(path, text).map_err(|e| format!("写 {} 失败：{e}", path.display()))
}
