//! aineo 命令行入口。

mod api;
use aineo_core::{
    action,
    activity::{self, Source},
    backup, catalog, check, guide,
    home::{Home, resolve_home},
    hotkeys,
    install::{self, InstallOptions, UpdateOutcome},
    launch::{self, Launched, Mode, RunState},
    manifest::Kind,
    migrate, prefs, profile,
    registry::{self, RegisterOptions},
    scaffold, settings, toggle, tray,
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
enum TrayCommand {
    /// 将未适配软件的托盘图标收进溢出区或恢复原状
    Fold {
        id: String,
        #[arg(value_parser=["on","off"])]
        state: String,
    },
}

#[derive(Subcommand)]
enum ProfileCommand {
    /// 导出配置方案，省略 -o 时输出 TOML
    Export {
        id: String,
        #[arg(short, long)]
        output: Option<PathBuf>,
        #[arg(long)]
        name: Option<String>,
        #[arg(long, default_value = "")]
        description: String,
    },
    /// 对比配置方案
    Preview { id: String, file: PathBuf },
    /// 对比并确认套用配置方案
    Apply {
        id: String,
        file: PathBuf,
        #[arg(long)]
        yes: bool,
    },
    /// 撤回最近一次套用
    Undo { id: String },
    /// 查看目录推荐方案
    List { id: String },
}

#[derive(Subcommand)]
enum Catalog {
    /// 校验清单并写入 index.json
    Build { dir: PathBuf },
    /// 校验目录中的软件清单
    Check { dir: PathBuf },
    /// 显示软件目录和本机状态
    List {
        #[arg(long)]
        refresh: bool,
        #[arg(long)]
        json: bool,
    },
    /// 校验目录清单并安装最新 Release
    Install { id: String },
}

#[derive(Subcommand)]
enum Command {
    #[cfg(windows)]
    #[command(hide = true)]
    Setup,
    /// 软件目录
    #[command(subcommand)]
    Catalog(Catalog),
    /// 管理配置方案
    #[command(subcommand)]
    Profile(ProfileCommand),
    /// 查看最近动态
    Activity {
        #[arg(long)]
        app: Option<String>,
        #[arg(long, conflicts_with = "me")]
        agent: bool,
        #[arg(long)]
        me: bool,
        #[arg(long)]
        failed: bool,
        #[arg(long, default_value_t = 50)]
        limit: usize,
        #[arg(long)]
        json: bool,
    },
    /// 查看托盘菜单或调整溢出区
    Tray {
        #[command(subcommand)]
        command: Option<TrayCommand>,
    },
    /// 管理 API 连接
    #[command(subcommand)]
    Api(api::Api),
    /// 迁移免安装软件，确认后另行删除旧文件夹
    Migrate {
        id: String,
        #[arg(long, conflicts_with = "remove_old")]
        dry_run: bool,
        #[arg(long)]
        remove_old: bool,
    },
    /// 放回原处并恢复快捷方式、自启和系统登记
    RestoreMigration { id: String },
    /// 卸载 aineo，必须选择保留或还原
    Teardown {
        #[arg(long, required_unless_present = "restore", conflicts_with = "restore")]
        keep: bool,
        #[arg(long)]
        restore: bool,
    },
    #[command(hide = true)]
    Elevated { file: PathBuf },
    /// 设置或清空软件的主分类
    Category {
        id: String,
        #[arg(required_unless_present = "clear", conflicts_with = "clear")]
        category: Option<String>,
        #[arg(long)]
        clear: bool,
    },
    /// 添加或删除标签
    Tag {
        id: String,
        #[arg(long, required_unless_present = "remove")]
        add: Vec<String>,
        #[arg(long)]
        remove: Vec<String>,
    },
    /// 查看或编辑主分类名单
    Categories {
        #[arg(long)]
        add: Option<String>,
        #[arg(long)]
        remove: Option<String>,
        #[arg(long, num_args = 2)]
        rename: Vec<String>,
    },
    /// 接入体检，省略 ID 时检查全部软件
    Check {
        id: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// 查看配置文件、设置项、开关和操作
    Settings {
        id: String,
        #[arg(long)]
        json: bool,
    },
    /// 列出全局快捷键，冲突项在前
    Hotkeys {
        #[arg(long)]
        json: bool,
    },
    /// 修改设置项，写入前自动备份
    Set {
        id: String,
        setting: String,
        #[arg(allow_hyphen_values = true)]
        value: String,
    },
    #[command(hide = true)]
    Autostart { id: String },
    /// 打开或关闭开关
    Toggle {
        id: String,
        toggle: String,
        #[arg(value_parser=["on","off"],required_unless_present="takeover")]
        state: Option<String>,
        /// 接管自启（本人一次授权）
        #[arg(long, conflicts_with = "state")]
        takeover: bool,
    },
    /// 执行一次操作
    Action { id: String, action: String },
    /// 读取配置原文，或从文件写入
    Config {
        id: String,
        config: String,
        #[arg(long)]
        write: Option<PathBuf>,
    },
    /// 按时间倒序列出配置备份
    Backups { id: String, config: String },
    /// 还原指定配置备份
    Restore {
        id: String,
        config: String,
        backup: String,
    },
    /// 创建软件文件夹和清单
    New { name: String },
    /// 显示接入规范
    Guide,
    /// 查看或修改 aineo 偏好
    Prefs {
        #[arg(long)]
        backup_keep: Option<usize>,
        /// 每日首次打开桌面时检查更新
        #[arg(long, value_parser = ["on", "off"])]
        auto_update_check: Option<String>,
        /// 界面主题（跟随系统、浅色、深色）
        #[arg(long, value_parser = ["system", "light", "dark"])]
        theme: Option<String>,
    },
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
    /// 在当前命令退出后更新 aineo 自身
    SelfUpdate,
    /// 检查 GitHub Release 软件和 aineo 的更新
    Outdated {
        /// 忽略当天的检查缓存
        #[arg(long)]
        refresh: bool,
        #[arg(long)]
        json: bool,
    },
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
    /// 打开软件声明的界面，必要时先启动软件
    Open { id: String },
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

fn run_profile(home: &Home, action: ProfileCommand) -> Result<(), Box<dyn std::error::Error>> {
    match action {
        ProfileCommand::Export {
            id,
            output,
            name,
            description,
        } => {
            let text = profile::export(
                home,
                &id,
                name.as_deref().unwrap_or(&id),
                &description,
                None,
            )?;
            if let Some(path) = output {
                std::fs::write(&path, text)
                    .map_err(|e| format!("软件「{id}」无法导出到「{}」：{e}", path.display()))?;
            } else {
                print!("{text}");
            }
        }
        ProfileCommand::Undo { id } => {
            profile::undo(home, &id)?;
            println!("已撤回「{id}」最近一次套用的方案");
        }
        ProfileCommand::List { id } => {
            for item in catalog::profiles(home, &id)? {
                println!("{}  {}  {}", item.file, item.name, item.description);
            }
        }
        ProfileCommand::Preview { ref id, ref file }
        | ProfileCommand::Apply {
            ref id, ref file, ..
        } => {
            let text = std::fs::read_to_string(file)
                .map_err(|e| format!("软件「{id}」无法读取「{}」：{e}", file.display()))?;
            let p = profile::parse(&text)
                .map_err(|e| format!("软件「{id}」方案「{}」：{e}", file.display()))?;
            println!("方案「{}」({}) → {id}", p.name, p.app);
            let rows = profile::preview(home, id, &p)?;
            for r in &rows {
                println!(
                    "{}  {} ({})  {} → {}  {}",
                    r.status,
                    r.label,
                    r.key,
                    r.current,
                    r.wanted,
                    r.reason.as_deref().unwrap_or("")
                );
            }
            if let ProfileCommand::Apply { yes, .. } = action {
                if !rows.iter().any(|r| r.status == "change") {
                    println!("无需套用");
                    return Ok(());
                }
                if !yes {
                    eprintln!("确认备份并套用到「{id}」？[y/N]");
                    let mut input = String::new();
                    std::io::stdin().read_line(&mut input)?;
                    if !matches!(
                        input.trim().to_ascii_lowercase().as_str(),
                        "y" | "yes" | "是"
                    ) {
                        println!("已取消");
                        return Ok(());
                    }
                }
                let result = profile::apply(home, id, &p)?;
                println!(
                    "已套用 {} 项{}",
                    result.changed,
                    if result.needs_restart {
                        "，需要重启软件"
                    } else {
                        ""
                    }
                );
            }
        }
    }
    Ok(())
}

fn main() -> ExitCode {
    if let Err(error) = aineo_handles::stop_inheriting() {
        eprintln!("警告：未能清除所有句柄的继承标记，捕获输出时可能要等到软件退出：{error}");
    }
    let command = match Cli::try_parse() {
        Ok(cli) => cli.command,
        Err(err) if err.use_stderr() => {
            // clap 的诊断会回显多余的参数。误把 key 传在命令行时不显示原文。
            if env::args_os().skip(1).take(2).eq(["api", "key"]) {
                eprintln!("用法：aineo api key <id>，key 只能从标准输入读取");
            } else {
                eprintln!("命令参数错误：{err}");
            }
            return ExitCode::FAILURE;
        }
        Err(err) => {
            print!("{err}");
            return ExitCode::SUCCESS;
        }
    };
    match activity::with_actor("命令行".into(), || run(command)) {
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
        #[cfg(windows)]
        Command::Setup => {
            let dir = resolve_home(None, &exe);
            aineo_core::setup::install(&dir)?;
            println!(
                "已为「{}」设置开始菜单、用户 PATH 和 aineo 链接",
                dir.display()
            );
        }
        Command::Profile(action) => run_profile(&home, action)?,
        Command::Catalog(action) => match action {
            Catalog::Build { dir } => {
                catalog::write_index(&dir)?;
                println!("已生成目录索引「{}」", dir.join("index.json").display());
            }
            Catalog::Check { dir } => {
                catalog::check(&dir)?;
                println!("目录校验通过");
            }
            Catalog::List { refresh, json } => {
                let list = catalog::list_with_refresh(&home, refresh)?;
                if json {
                    println!("{}", serde_json::to_string_pretty(&list)?);
                } else {
                    if list.stale {
                        eprintln!("目录可能不是最新");
                    }
                    for error in list.errors {
                        eprintln!("{}：{}", error.folder, error.reason);
                    }
                    for app in list.apps {
                        let state = match app.status {
                            catalog::Status::Available => "未安装",
                            catalog::Status::Installed => "已安装",
                            catalog::Status::Updatable => "可更新",
                        };
                        let item = app.entry;
                        println!("{}  {}  {}  {}", item.id, item.name, item.repo, state);
                    }
                }
            }
            Catalog::Install { id } => {
                let app = activity::record_app(
                    &home,
                    Some(id.clone()),
                    "install",
                    catalog::install(&home, &id),
                )?;
                println!("已安装：{} {}", app.manifest.id, app.manifest.version);
                show_install(&app);
            }
        },
        Command::Activity {
            app,
            agent,
            me,
            failed,
            limit,
            json,
        } => {
            let source = if agent {
                Source::Agent
            } else if me {
                Source::Me
            } else {
                Source::All
            };
            let rows = activity::query(
                &home,
                activity::Filter {
                    app,
                    source,
                    failed_only: failed,
                    limit,
                    before: None,
                },
            )?
            .records;
            if json {
                println!("{}", serde_json::to_string_pretty(&rows)?);
            } else {
                for row in rows {
                    let status = if row.ok {
                        "成功".into()
                    } else {
                        row.error.map_or("失败".into(), |e| format!("失败（{e}）"))
                    };
                    let line = format!(
                        "{} {} {} {} {}",
                        activity::format_time(row.time),
                        row.actor,
                        activity::action_name(&row.action),
                        row.app.as_deref().unwrap_or("-"),
                        status
                    );
                    println!("{}", line.replace(['\r', '\n'], " "));
                }
            }
        }
        Command::Tray { command } => match command {
            None => println!("{}", serde_json::to_string_pretty(&tray::menu(&home))?),
            Some(TrayCommand::Fold { id, state }) => {
                tray::fold(&home, &toggle::SystemHost, &id, state == "on")?
            }
        },
        Command::Api(cmd) => api::run(&home, cmd)?,
        Command::Migrate {
            id,
            dry_run,
            remove_old,
        } => {
            if dry_run {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&migrate::plan(&home, &id)?)?
                );
            } else if remove_old {
                migrate::remove_old(&home, &id)?;
                println!("已删除「{id}」的旧文件夹");
            } else {
                let plan =
                    activity::record_result(&home, &id, "migrate_app", migrate::run(&home, &id))?;
                println!(
                    "「{id}」已迁移至「{}」。确认可以删除旧文件夹「{}」后，运行 aineo migrate {id} --remove-old",
                    plan.to.display(),
                    plan.from.display()
                );
            }
        }
        Command::RestoreMigration { id } => {
            activity::record_result(
                &home,
                &id,
                "restore_migration",
                migrate::restore(&home, &id),
            )?;
            println!("已还原「{id}」");
        }
        Command::Teardown { restore, .. } => {
            if let Some(path) = migrate::teardown(&home, restore)? {
                println!("还原说明已写入「{}」", path.display());
            } else {
                println!("已保留所有软件和配置，退出后可删除 aineo 程序，装回同一目录即可读取。");
            }
        }
        Command::Autostart { id } => toggle::autostart(&home, &id)?,
        Command::Elevated { file } => migrate::elevated(&home, &file)?,
        Command::Category { id, category, .. } => activity::record_result(
            &home,
            &id,
            "set_category",
            registry::set_category(&home, &id, category),
        )?,
        Command::Tag { id, add, remove } => {
            let mut tags = registry::info(&home, &id)?.manifest.tags;
            for name in add {
                if !tags.contains(&name) {
                    tags.push(name);
                }
            }
            tags.retain(|name| !remove.contains(name));
            activity::record_result(&home, &id, "set_tags", registry::set_tags(&home, &id, tags))?;
        }
        Command::Categories {
            add,
            remove,
            rename,
        } => {
            if let Some(n) = add {
                prefs::add_category(&home, &n)?;
            }
            if let Some(n) = remove {
                prefs::remove_category(&home, &n)?;
            }
            if let [old, new] = rename.as_slice() {
                prefs::rename_category(&home, old, new)?;
            }
            for n in prefs::load(&home)?.categories {
                println!("{n}");
            }
        }
        Command::Check { id, json } => {
            let apps = match &id {
                Some(id) => vec![check::app(&home, id)?],
                None => check::all(&home)?,
            };
            let passed = apps.iter().all(|r| r.passed);
            if json {
                println!("{}", json!({"passed":passed,"apps":apps}));
            } else {
                show_check(&apps, id.is_none());
            }
            if !passed {
                std::process::exit(1);
            }
        }
        Command::Settings { id, json } => {
            let view = settings::describe(&home, &id)?;
            if json {
                println!("{}", serde_json::to_string(&view)?);
            } else {
                for c in view.configs {
                    println!("配置文件 {}  {}  {}", c.id, c.format, c.path.display());
                    if let Some(error) = c.error {
                        println!("! {error}");
                    }
                    for s in c.settings {
                        println!(
                            "  {}  {} = {}{}  {}  {}",
                            s.id,
                            s.label,
                            s.value,
                            if s.is_default { "（默认）" } else { "" },
                            json!(s.kind),
                            json!(s.apply)
                        );
                        if let Some(help) = s.help {
                            println!("    {help}")
                        }
                        for choice in s.options {
                            println!("    {}  {}", choice.value, choice.label);
                        }
                    }
                }
                for t in view.toggles {
                    println!("开关 {}  {}  {}", t.id, t.label, t.state);
                    for part in t.parts {
                        if let Some(e) = part.error {
                            println!("! {e}")
                        }
                    }
                }
                for a in view.actions {
                    println!("操作 {}  {}", a.id, a.label);
                }
            }
        }
        Command::Hotkeys { json } => {
            let view = hotkeys::overview(&home, &toggle::SystemHost);
            if json {
                println!("{}", serde_json::to_string_pretty(&view)?);
            } else {
                for error in &view.errors {
                    eprintln!("! {}：{}", error.folder, error.reason);
                }
                for row in &view.rows {
                    let combo = row
                        .combo
                        .map(|combo| combo.to_string())
                        .unwrap_or_else(|| "未设置".into());
                    let source = match row.source {
                        hotkeys::Source::Managed => "设置项",
                        hotkeys::Source::Fixed => "固定",
                        hotkeys::Source::External => "外部",
                        hotkeys::Source::System => "系统",
                    };
                    let editable = if row.editable { "可改" } else { "不可改" };
                    let enabled = if row.enabled { "" } else { "  未启用" };
                    let conflict = if row.conflict {
                        format!("  冲突（{}）", row.owners.join("、"))
                    } else {
                        String::new()
                    };
                    let error = row
                        .error
                        .as_deref()
                        .map(|error| format!("  {error}"))
                        .unwrap_or_default();
                    if row.source == hotkeys::Source::External {
                        let owner = match (row.candidates.as_slice(), row.certain) {
                            ([], _) => "占用者未知".into(),
                            (names, true) => names.join("、"),
                            (names, false) => format!("可能是 {}", names.join(" 或 ")),
                        };
                        println!("{owner}  {combo}  {source}  {editable}{conflict}");
                        continue;
                    }
                    println!(
                        "{}  {}  {}  {}  {source}  {editable}{enabled}{conflict}{error}",
                        row.app_name, row.label, combo, row.id
                    );
                }
            }
        }
        Command::Set { id, setting, value } => {
            let app = registry::info(&home, &id)?;
            let s = app
                .manifest
                .setting
                .iter()
                .find(|s| s.id == setting)
                .ok_or_else(|| format!("软件「{id}」没有设置项「{setting}」"))?;
            let raw = json!(value);
            let value = match s.kind {
                Kind::Hotkey => json!(
                    parse_hotkey_arg(&value)
                        .map_err(|e| format!("软件「{id}」设置项「{setting}」：{e}"))?
                ),
                Kind::Text => raw,
                Kind::Select if s.options.iter().any(|o| o.value == raw) => raw,
                _ => serde_json::from_str(&value).unwrap_or(raw),
            };
            println!("{}", json!(settings::set(&home, &id, &setting, value)?));
        }
        Command::Toggle {
            id,
            toggle,
            takeover: true,
            ..
        } => {
            toggle::takeover_toggle(&home, &id, &toggle)?;
            println!("软件「{id}」已接管自启");
        }
        Command::Toggle {
            id, toggle, state, ..
        } => println!(
            "{}",
            json!(toggle::set(
                &home,
                &toggle::SystemHost,
                &id,
                &toggle,
                state.as_deref() == Some("on")
            )?)
        ),
        Command::Action { id, action } => {
            let result = action::run(&home, &id, &action)?;
            println!("{}", json!(result));
            if result.timed_out {
                return Err(format!("软件「{id}」操作「{action}」超时，已结束进程").into());
            }
        }
        Command::Config { id, config, write } => {
            if let Some(path) = write {
                let text = std::fs::read_to_string(&path)
                    .map_err(|e| format!("软件「{id}」无法读取「{}」：{e}", path.display()))?;
                println!(
                    "{}",
                    json!(settings::write_raw(&home, &id, &config, &text)?)
                );
            } else {
                print!("{}", settings::read_raw(&home, &id, &config)?);
            }
        }
        Command::Backups { id, config } => {
            for b in backup::list(&home, &id, &config)? {
                println!("{}", b.name)
            }
        }
        Command::Restore { id, config, backup } => {
            println!("{}", json!(backup::restore(&home, &id, &config, &backup)?))
        }
        Command::New { name } => {
            let app = scaffold::new_app(&home, &name)?;
            println!("已新建：{}  {}", app.manifest.id, app.dir.display());
        }
        Command::Guide => print!("{}", guide::GUIDE),
        Command::Prefs {
            backup_keep,
            theme,
            auto_update_check,
        } => {
            if let Some(state) = auto_update_check {
                prefs::set_auto_update_check(&home, state == "on")?;
                println!("auto_update_check = {state}");
            }
            if let Some(n) = backup_keep {
                prefs::set_backup_keep(&home, n)?;
            }
            let p = match theme {
                Some(theme) => prefs::set_theme(&home, &theme)?,
                None => prefs::load(&home)?,
            };
            println!("backup_keep = {}", p.backup_keep);
            println!("theme = {}", p.theme);
        }
        Command::Mcp => tokio::runtime::Runtime::new()?.block_on(aineo_mcp::serve(home))?,
        Command::Install {
            repo,
            id,
            asset,
            entry,
            no_verify,
        } => {
            let app = activity::record_app(
                &home,
                id.clone(),
                "install",
                install::install(
                    &home,
                    &repo,
                    InstallOptions {
                        id,
                        asset,
                        entry,
                        no_verify,
                    },
                ),
            )?;
            println!("已安装：{} {}", app.manifest.id, app.manifest.version);
            show_install(&app);
        }
        Command::SelfUpdate => {
            aineo_core::self_update::start(&home, false)?;
            println!("aineo 将在后台更新，请在 60 秒内退出同目录的桌面和 MCP 服务。");
        }
        Command::Outdated { refresh, json } => {
            let report = aineo_core::updates::check(&home, refresh)?;
            if json {
                println!("{}", serde_json::to_string(&report)?);
            } else {
                if report.apps.is_empty() && report.aineo.is_none() && report.error.is_none() {
                    println!("已是最新版本");
                }
                for app in report.apps {
                    println!("{}  {} → {}", app.id, app.from, app.to);
                }
                if let Some(item) = report.aineo {
                    println!("aineo  {} → {}", item.current, item.latest);
                }
                if let Some(error) = report.error {
                    eprintln!("部分更新检查失败，已保留上次结果：{error}");
                }
            }
        }
        Command::Update { id } => {
            match activity::record_result(&home, &id, "update", install::update(&home, &id))? {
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
                let state = match launch::try_status(&home, &m.id) {
                    Ok(state) => state,
                    Err(error) => {
                        scan.errors.push(registry::ScanError {
                            folder: m.id.clone(),
                            reason: error.to_string(),
                        });
                        RunState::Stopped
                    }
                };
                if json {
                    let mut row = json!({
                                           "id": m.id, "name": m.name, "version": m.version,
                                           "source": m.source.kind(), "cwd": m.run.cwd,
                                           "running": state.is_running(), "external": state.is_external()
                    });
                    if let Some(n) = m.category {
                        row["category"] = json!(n);
                    }
                    if let Some(url) = m.homepage {
                        row["homepage"] = json!(url);
                    }
                    apps.push(row);
                } else {
                    let label = if state.is_running() {
                        "  运行中"
                    } else {
                        ""
                    };
                    let mut label = label.to_owned();
                    if let Some(n) = m.category {
                        label.push_str(&format!("  {n}"));
                    }
                    if let Some(url) = m.homepage {
                        label.push_str(&format!("  {url}"));
                    }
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
                let state = launch::status(&home, &id);
                info["running"] = json!(state.is_running());
                info["external"] = json!(state.is_external());
                println!("{info}");
            } else {
                println!("{}  {}  {}  {}", m.id, m.name, m.version, m.source.kind());
                println!("说明：{}", m.description);
                if let Some(n) = m.category {
                    println!("分类：{n}");
                }
                if let Some(url) = m.homepage {
                    println!("主页：{url}");
                }
                if let Some(ui) = m.ui {
                    println!("界面地址：{}", ui.url);
                }
                if !m.tags.is_empty() {
                    println!("标签：{}", m.tags.join("、"));
                }
                println!("程序：{}", m.run.program);
                if !m.run.args.is_empty() {
                    let args = m
                        .run
                        .args
                        .iter()
                        .map(|a| {
                            if a.is_empty() || a.contains(char::is_whitespace) || a.contains('"') {
                                format!("\"{}\"", a.replace('"', "\\\""))
                            } else {
                                a.clone()
                            }
                        })
                        .collect::<Vec<_>>();
                    println!("参数：{}", args.join(" "));
                }
                println!("工作目录：{}", m.run.cwd.display());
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
            let app = activity::record_app(
                &home,
                id.clone(),
                "register",
                registry::register(&home, &path, RegisterOptions { id, entry, copy }),
            )?;
            println!("已登记：{}", app.manifest.id);
        }
        Command::Uninstall { id, purge } => {
            activity::record_result(
                &home,
                &id,
                "uninstall",
                registry::uninstall(&home, &id, purge),
            )?;
            println!("已卸载：{id}");
        }
        Command::Open { id } => {
            aineo_core::ui::open(&home, &id, open_url)?;
            println!("已打开界面：{id}");
        }
        Command::Run { id, wait } => {
            let mode = if wait { Mode::Wait } else { Mode::Detached };
            match activity::record_result(&home, &id, "launch", launch::launch(&home, &id, mode))? {
                Launched::Detached { pid } => println!("已启动：{id}（pid {pid}）"),
                Launched::Exited { code } => std::process::exit(code),
            }
        }
        Command::Stop { id } => {
            activity::record_result(&home, &id, "stop", launch::stop(&home, &id))?;
            println!("已停止：{id}");
        }
    }
    Ok(())
}

fn open_url(url: &str) -> Result<(), String> {
    #[cfg(windows)]
    let mut command = {
        let root = std::env::var_os("SystemRoot").ok_or("找不到 Windows 系统目录")?;
        let system = std::path::Path::new(&root).join("System32");
        let mut cmd = std::process::Command::new(system.join("rundll32.exe"));
        cmd.current_dir(system).arg("url.dll,FileProtocolHandler");
        cmd
    };
    #[cfg(target_os = "macos")]
    let mut command = std::process::Command::new("/usr/bin/open");
    #[cfg(not(any(windows, target_os = "macos")))]
    let mut command = std::process::Command::new("xdg-open");
    let status = command
        .arg(url)
        .status()
        .map_err(|e| format!("调用系统浏览器失败：{e}"))?;
    if !status.success() {
        return Err(format!("调用系统浏览器失败：{status}"));
    }
    Ok(())
}

fn parse_hotkey_arg(value: &str) -> Result<Vec<String>, String> {
    let text = value.trim();
    if text.is_empty() {
        return Ok(vec![]);
    }
    if let Ok(combo) = hotkeys::Combo::parse(text) {
        return Ok(vec![combo.to_string()]);
    }
    let mut combos = Vec::new();
    for part in text.split(',') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        let combo = hotkeys::Combo::parse(part).map_err(|e| format!("按键写法无效：{e}"))?;
        combos.push(combo.to_string());
    }
    if combos.is_empty() {
        return Err("按键写法无效".into());
    }
    Ok(combos)
}

fn show_check(apps: &[check::Report], summary: bool) {
    use check::Level;
    for report in apps {
        let id = &report.id;
        if report.findings.is_empty() {
            println!("{id}  没有发现问题");
            continue;
        }
        let must = report
            .findings
            .iter()
            .filter(|f| f.level == Level::Must)
            .count();
        let should = report.findings.len() - must;
        println!("{id}  必须改 {must} 处，建议改 {should} 处");
        for f in &report.findings {
            let level = match f.level {
                Level::Must => "必须改",
                Level::Should => "建议改",
            };
            println!("  {level}  {}  {}", f.at, f.problem);
            println!("          怎么改：{}", f.fix);
        }
    }
    if summary {
        let total = apps.len();
        let must = apps.iter().filter(|r| !r.passed).count();
        let clean = apps.iter().filter(|r| r.findings.is_empty()).count();
        let should = total - must - clean;
        println!("共检查 {total} 个软件：{must} 个必须改，{should} 个只有建议，{clean} 个没有问题");
    }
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
