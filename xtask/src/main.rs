//! 开发工作流命令：`cargo xtask <命令>`。只用标准库，工作流本身不用下载依赖。
//! 流程与分工见 ai/README.md。

mod dispatch;
mod gate;
mod land;
mod package;
mod util;

use std::process::ExitCode;

const USAGE: &str = "用法：cargo xtask <命令>
  package [--skip-build --from <目录>]  打包 Windows 程序和校验文件
  gate                          门禁：fmt --check、clippy -D warnings、test，回执写进 work/gates/
  worktree <ID>                 为变更开工作树 work/ch-<ID>（分支 ai/<ID>）
  dispatch <ID> [--effort low|medium|high] [--model M] [--resume]
                                把 openspec 变更派给 Codex，立即返回运行目录
  status [ID]                   看派单进度（status.txt 最后一行）
  land <ID> -m <说明> [--keep-spec] [--no-push]
                                合入：提交工作树 → 合 main → 门禁 → 合入 → 归档规格 → 清理 → 推送";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let rest = args.get(1..).unwrap_or_default();
    let result = match args.first().map(String::as_str) {
        Some("package") => package::run(rest),
        Some("gate") => gate::run(),
        Some("worktree") => util::worktree_command(rest),
        Some("dispatch") => dispatch::run(rest),
        Some("status") => dispatch::status(rest),
        Some("land") => land::run(rest),
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("xtask：{error}");
            ExitCode::FAILURE
        }
    }
}
