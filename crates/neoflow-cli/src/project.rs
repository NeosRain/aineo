use clap::Subcommand;
use neoflow_core::{home::Home, projects};
use serde_json::json;

#[derive(Subcommand)]
pub enum Project {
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
