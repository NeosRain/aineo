//! 门禁：格式、clippy、测试全部跑完再给结论，回执写进主目录 work/gates/<时间>-<分支>/receipt.json。

use crate::util::{Res, git, main_root, now, repo_root};
use std::process::Command;
use std::time::Instant;

const STEPS: [(&str, &[&str]); 3] = [
    ("格式", &["fmt", "--all", "--check"]),
    (
        "clippy",
        &[
            "clippy",
            "--workspace",
            "--all-targets",
            "--",
            "-D",
            "warnings",
        ],
    ),
    ("测试", &["test", "--workspace"]),
];

pub fn run() -> Res {
    let root = repo_root()?;
    let main = main_root(&root)?;
    let branch = git(&root, &["rev-parse", "--abbrev-ref", "HEAD"])?
        .trim()
        .to_string();
    let commit = git(&root, &["rev-parse", "HEAD"])?.trim().to_string();
    let mut rows = Vec::new();
    for (name, args) in STEPS {
        println!("== 门禁 · {name}：cargo {}", args.join(" "));
        let started = Instant::now();
        let ok = Command::new("cargo")
            .args(args)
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
