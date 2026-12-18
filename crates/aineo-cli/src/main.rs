//! aineo 命令行入口。

use aineo_core::{
    home::{Home, resolve_home},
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
        Command::Version => println!("aineo {}", aineo_core::version()),
        Command::List { json } => {
            let scan = registry::scan(&home);
            if json {
                let apps: Vec<_> = scan.apps.iter().map(|app| {
                    let m = &app.manifest;
                    json!({"id":m.id, "name":m.name, "version":m.version, "source":m.source.kind(), "cwd":m.run.cwd})
                }).collect();
                println!("{}", json!({"apps":apps, "errors":scan.errors}));
            } else {
                for app in scan.apps {
                    let m = app.manifest;
                    println!("{}  {}  {}  {}", m.id, m.name, m.version, m.source.kind());
                }
                for error in scan.errors {
                    println!("! {}：{}", error.folder, error.reason);
                }
            }
        }
        Command::Info { id, json } => {
            let m = registry::info(&home, &id)?.manifest;
            if json {
                println!("{}", serde_json::to_string(&m)?);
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
    }
    Ok(())
}
