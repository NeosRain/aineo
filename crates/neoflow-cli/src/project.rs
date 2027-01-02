use clap::{Parser, Subcommand};
use neoflow_core::{home::Home, projects};
use projects::experience;
use serde_json::json;

#[derive(Parser)]
#[command(
    name = "neoflow project experience",
    bin_name = "neoflow project experience"
)]
enum Experience {
    /// 按意图检索，空查询列出全部
    Search {
        #[arg(default_value = "")]
        query: String,
    },
    /// 查看证据、源码状态和复用记录
    Get { id: String },
    /// 保存 JSON 草稿，必填 project、title、summary
    Save { draft: String },
    /// 记录采用或放弃的结论
    Reuse {
        id: String,
        project: String,
        note: String,
        #[arg(long)]
        declined: bool,
    },
    /// 查询本地提交及 Entire 检查点
    Trace { id: String },
    /// 显式调用本机 agent-history 查询已登记项目的历史
    History { project: String, query: String },
    /// 显式调用 ov 查询已配置的 NeoFlow 资源库
    Viking { query: String },
    /// 导出已认可且原件一致的摘要用于 OpenViking
    Export,
}

impl Experience {
    fn run(self, home: &Home) -> Result<serde_json::Value, Box<dyn std::error::Error>> {
        Ok(match self {
            Self::Search { query } => json!(experience::search(home, &query)?),
            Self::Get { id } => json!(experience::get(home, &id)?),
            Self::Save { draft } => json!(experience::save(
                home,
                serde_json::from_str(&draft)?,
                vec![]
            )?),
            Self::Reuse {
                id,
                project,
                note,
                declined,
            } => json!(experience::record(
                home,
                experience::Reuse {
                    id,
                    project,
                    note,
                    adopted: !declined
                }
            )?),
            Self::Trace { id } => json!(experience::trace(home, &id)?),
            Self::History { project, query } => json!(experience::history(home, &project, &query)?),
            Self::Viking { query } => experience::viking(&query)?,
            Self::Export => json!(experience::export(home)?),
        })
    }
}

#[derive(Subcommand)]
pub enum Project {
    /// 跨项目功能经验、源码和历史
    // 独立构造这一组帮助与参数，避免 Windows 调试构建在生成整个 CLI 命令树时耗尽主线程栈。
    #[command(disable_help_flag = true)]
    Experience {
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
    /// 输出看板、资源、模板和借用队列
    List,
    /// 只读发现本机尚未登记的元工具
    Discover,
    /// 本地工作区和上游记录，缺省列出所有未归档项目
    Git { project: Option<String> },
    /// 检查项目 Skill。显式指定 --fill 和当前修订号才补齐缺失入口
    Skills {
        project: String,
        #[arg(long, requires = "revision")]
        fill: bool,
        #[arg(long, requires = "fill")]
        revision: Option<u64>,
    },
    /// 查看本项目的开工指引和当前资源
    Brief { project: String },
    /// 按项目操作 JSON 修改看板，--revision 可防止覆盖并发更新
    Edit {
        change: String,
        #[arg(long)]
        revision: Option<u64>,
    },
    /// 借用已关联设备。同一会话重复申请可查看队位，position 为 0 时可用
    Borrow {
        project: String,
        resource: String,
        owner: String,
    },
    /// 归还设备或取消排队，必须使用原票据和会话标识
    Release { ticket: String, owner: String },
}
pub fn run(home: &Home, cmd: Project) -> Result<(), Box<dyn std::error::Error>> {
    let result = match cmd {
        Project::Experience { args } => {
            let argv = std::iter::once("experience".to_owned()).chain(args);
            match Experience::try_parse_from(argv) {
                Ok(action) => action.run(home)?,
                Err(e) if !e.use_stderr() => {
                    print!("{e}");
                    return Ok(());
                }
                Err(e) => return Err(e.into()),
            }
        }
        Project::List => json!(projects::load(home)?),
        Project::Discover => json!(projects::discover(home)?),
        Project::Git { project } => json!(projects::load(home)?.git_overview(project.as_deref())),
        Project::Skills {
            project, revision, ..
        } => json!(match revision {
            Some(revision) => projects::fill_skills(home, &project, revision)?,
            None => projects::check_skills(home, &project)?,
        }),
        Project::Brief { project } => {
            println!("{}", projects::load(home)?.brief(&project)?);
            return Ok(());
        }
        Project::Edit { change, revision } => json!(projects::edit(
            home,
            revision,
            serde_json::from_str(&change)?
        )?),
        Project::Borrow {
            project,
            resource,
            owner,
        } => json!(projects::borrow(home, &project, &resource, &owner)?),
        Project::Release { ticket, owner } => {
            projects::release(home, &ticket, &owner)?;
            json!({"released":ticket})
        }
    };
    println!("{result}");
    Ok(())
}
