//! 门禁：前端构建与测试（有桌面界面时）、格式、clippy、测试全部跑完再给结论，
//! 回执写进主目录 work/gates/<时间>-<分支>/receipt.json。

use crate::util::{Res, git, main_root, now, repo_root};
use std::path::Path;
use std::process::Command;
use std::time::Instant;

const DESKTOP: &str = "apps/desktop";

struct Step {
    name: &'static str,
    program: &'static str,
    args: Vec<&'static str>,
}

fn steps(root: &Path) -> Vec<Step> {
    let mut steps = Vec::new();
    // Tauri 编译时要求前端产物已存在，所以前端构建排在 Rust 检查之前
    if root.join(DESKTOP).join("package.json").is_file() {
        // Windows 上 pnpm 是 pnpm.cmd，Command 不会自己补扩展名
        let (program, prefix): (&str, Vec<&str>) = if cfg!(windows) {
            ("cmd", vec!["/C", "pnpm"])
        } else {
            ("pnpm", vec![])
        };
        for (name, script) in [("前端构建", "build"), ("前端测试", "test")] {
            let mut args = prefix.clone();
            args.extend(["--dir", DESKTOP, script]);
            steps.push(Step {
                name,
                program,
                args,
            });
        }
    }
    steps.push(Step {
        name: "格式",
        program: "cargo",
        args: vec!["fmt", "--all", "--check"],
    });
    steps.push(Step {
        name: "clippy",
        program: "cargo",
        args: vec![
            "clippy",
            "--workspace",
            "--all-targets",
            "--",
            "-D",
            "warnings",
        ],
    });
    steps.push(Step {
        name: "测试",
        program: "cargo",
        args: vec!["test", "--workspace"],
    });
    steps
}

pub fn run() -> Res {
    let root = repo_root()?;
    let main = main_root(&root)?;
    let branch = git(&root, &["rev-parse", "--abbrev-ref", "HEAD"])?
        .trim()
        .to_string();
    let commit = git(&root, &["rev-parse", "HEAD"])?.trim().to_string();
    let mut rows = Vec::new();
    for step in steps(&root) {
        let name = step.name;
        println!("== 门禁 · {name}：{} {}", step.program, step.args.join(" "));
        let started = Instant::now();
        let ok = Command::new(step.program)
            .args(&step.args)
            .current_dir(&root)
            .status()
            .is_ok_and(|s| s.success());
        let secs = started.elapsed().as_secs();
        println!("== {name}：{}（{secs}s）", if ok { "通过" } else { "失败" });
        rows.push(format!(
            "    {{\"step\": \"{name}\", \"ok\": {ok}, \"seconds\": {secs}}}"
        ));
    }
    let passed = !rows.iter().any(|r| r.contains("\"ok\": false"));
    let dir = main.join("work").join("gates").join(format!(
        "{}-{}",
        now(&root)?.stamp,
        branch.replace('/', "-")
    ));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let receipt = format!(
        "{{\n  \"branch\": \"{branch}\",\n  \"commit\": \"{commit}\",\n  \"dirty\": {},\n  \"passed\": {passed},\n  \"steps\": [\n{}\n  ]\n}}\n",
        !git(&root, &["status", "--porcelain"])?.trim().is_empty(),
        rows.join(",\n")
    );
    std::fs::write(dir.join("receipt.json"), receipt).map_err(|e| e.to_string())?;
    println!("回执：{}", dir.join("receipt.json").display());
    if passed {
        println!("GATE PASSED");
        Ok(())
    } else {
        Err("门禁未通过".into())
    }
}
