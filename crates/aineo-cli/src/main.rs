//! aineo 命令行入口。

use aineo_core::{
    home::{Home, resolve_home},
    install::{self, InstallOptions, UpdateOutcome},
    launch::{self, Launched, Mode, RunState},
    registry::{self, RegisterOptions},
};
use clap::{Parser, Subcommand};
use serde_json::json;
use std::{env, path::PathBuf, process::ExitCode};

#[derive(Parser)]
#[command(name = "aineo", version, about = "AI 软件管理中枢")]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// 通过标准输入输出运行 MCP Server
    Mcp,
    /// 从 GitHub 安装软件
    Install {
        /// owner/name 或 GitHub 仓库地址
        repo: String,
        #[arg(long)]
        id: Option<String>,
        /// Release 资产文件名
        #[arg(long)]
        asset: Option<String>,
        /// 入口命令，例如 "python main.py"
        #[arg(long)]
        entry: Option<String>,
        /// 允许安装缺少 SHA256 校验值的资产
        #[arg(long)]
        no_verify: bool,
    },
    /// 更新从 GitHub 安装的软件
    Update { id: String },
    /// 列出已登记的软件
    List {
        #[arg(long)]
        json: bool,
    },
    /// 查看软件清单
    Info {
        id: String,
        #[arg(long)]
        json: bool,
    },
    /// 登记本地软件文件夹
    Register {
        path: PathBuf,
        #[arg(long)]
        id: Option<String>,
        /// 入口命令，例如 "python admask.py"
        #[arg(long)]
        entry: Option<String>,
        /// 将本体拷贝进软件文件夹
        #[arg(long)]
        copy: bool,
    },
    /// 卸载已登记的软件
    Uninstall {
        id: String,
        /// 一并删除拷贝登记的软件配置
        #[arg(long)]
        purge: bool,
    },
    /// 启动软件，默认在后台运行
    Run {
        id: String,
        /// 在前台等待软件退出
        #[arg(long)]
        wait: bool,
    },
    /// 停止后台运行的软件
    Stop { id: String },
    /// 显示版本
    Version,
}

fn main() -> ExitCode {
    let command = match Cli::try_parse() {
        Ok(cli) => cli.command,
        Err(err) if err.use_stderr() => {
            eprintln!("命令参数错误：{err}");
            return ExitCode::FAILURE;
        }
        Err(err) => {
            print!("{err}");
            return ExitCode::SUCCESS;
        }
    };
    match run(command) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn run(command: Option<Command>) -> Result<(), Box<dyn std::error::Error>> {
    let Some(command) = command else {
        println!(
            "aineo {} · AI 软件管理中枢（早期开发中）",
            aineo_core::version()
        );
        println!("用法：aineo version");
        println!("查看所有命令：aineo --help");
        return Ok(());
    };
    let exe = env::current_exe().map_err(|e| format!("无法确定 aineo 所在路径：{e}"))?;
    let home = Home::new(resolve_home(env::var_os("AINEO_HOME").as_deref(), &exe));
    match command {
        Command::Mcp => tokio::runtime::Runtime::new()?.block_on(aineo_mcp::serve(home))?,
        Command::Install {
            repo,
            id,
            asset,
            entry,
            no_verify,
        } => {
            let app = install::install(
                &home,
                &repo,
                InstallOptions {
                    id,
                    asset,
                    entry,
                    no_verify,
                },
            )?;
            println!("已安装：{} {}", app.manifest.id, app.manifest.version);
            show_install(&app);
        }
        Command::Update { id } => {
            match install::update(&home, &id)? {
                UpdateOutcome::UpToDate => println!("{id} 已是最新，无需更新"),
                UpdateOutcome::Updated { from, to } => println!("已更新：{id} {from} → {to}"),
            }
            show_install(&registry::info(&home, &id)?);
        }
        Command::Version => println!("aineo {}", aineo_core::version()),
        Command::List { json } => {
            let mut scan = registry::scan(&home);
            let mut apps = Vec::new();
            for app in scan.apps {
                let m = app.manifest;
                let running = match launch::try_status(&home, &m.id) {
                    Ok(state) => matches!(state, RunState::Running { .. }),
                    Err(error) => {
                        scan.errors.push(registry::ScanError {
                            folder: m.id.clone(),
                            reason: error.to_string(),
                        });
                        false
                    }
                };
                if json {
                    apps.push(json!({
                        "id": m.id, "name": m.name, "version": m.version,
                        "source": m.source.kind(), "cwd": m.run.cwd, "running": running
                    }));
                } else {
                    let label = if running { "  运行中" } else { "" };
                    println!(
                        "{}  {}  {}  {}{label}",
                        m.id,
                        m.name,
                        m.version,
                        m.source.kind()
                    );
                }
            }
            if json {
                println!("{}", json!({"apps":apps, "errors":scan.errors}));
            } else {
                for error in scan.errors {
                    println!("! {}：{}", error.folder, error.reason);
                }
            }
        }
        Command::Info { id, json } => {
            let m = registry::info(&home, &id)?.manifest;
            if json {
                let mut info = serde_json::to_value(&m)?;
                info["running"] = json!(matches!(
                    launch::status(&home, &id),
                    RunState::Running { .. }
                ));
                println!("{info}");
            } else {
                println!("{}  {}  {}  {}", m.id, m.name, m.version, m.source.kind());
                println!("说明：{}", m.description);
                println!(
                    "程序：{}\n参数：{:?}\n工作目录：{}",
                    m.run.program,
                    m.run.args,
                    m.run.cwd.display()
                );
                if let aineo_core::manifest::Source::Local { path } = m.source {
                    println!("原文件夹：{}", path.display());
                }
            }
        }
        Command::Register {
            path,
            id,
            entry,
            copy,
        } => {
            let app = registry::register(&home, &path, RegisterOptions { id, entry, copy })?;
            println!("已登记：{}", app.manifest.id);
        }
        Command::Uninstall { id, purge } => {
            registry::uninstall(&home, &id, purge)?;
            println!("已卸载：{id}");
        }
        Command::Run { id, wait } => {
            let mode = if wait { Mode::Wait } else { Mode::Detached };
            match launch::launch(&home, &id, mode)? {
                Launched::Detached { pid } => println!("已启动：{id}（pid {pid}）"),
                Launched::Exited { code } => std::process::exit(code),
            }
        }
        Command::Stop { id } => {
            launch::stop(&home, &id)?;
            println!("已停止：{id}");
        }
    }
    Ok(())
}

fn show_install(app: &registry::App) {
    use aineo_core::manifest::Source;
    println!("软件文件夹：{}", app.dir.display());
    match &app.manifest.source {
        Source::GithubRelease {
            asset, verified, ..
        } => {
            let status = if *verified {
                "SHA256 已校验"
            } else {
                "未校验"
            };
            println!("资产：{asset}（{status}）");
        }
        Source::Git { rev, .. } => println!("Git 提交：{rev}（无 Release 资产）"),
        _ => {}
    }
}
