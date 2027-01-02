//! 开发项目、流程模板和资源引用。项目 ID 与软件 ID 分开，所有入口共享同一个根目录。
mod builtin;
mod devices;
mod discovery;
pub mod experience;
mod git;
pub use discovery::{Discovery, discover};
pub use git::{GitFile, GitRow, GitStatus};
mod skills;
pub use skills::{SkillReport, SkillStatus, check_skills, fill_skills};
mod store;
pub use devices::{Lease, Ticket, borrow, release};
pub use store::load;

use crate::{
    home::Home,
    registry::{self, Result, invalid, io_error},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
};

#[derive(Deserialize, Serialize, Debug, PartialEq, Eq, Clone, Copy, Default)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    #[default]
    Later,
    Active,
    Done,
    Archived,
}

#[derive(Deserialize, Serialize, Debug, PartialEq, Eq, Clone, Copy)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Skill,
    Component,
    Environment,
    Device,
    Software,
}

#[derive(Deserialize, Serialize, Debug)]
pub struct Resource {
    pub id: String,
    pub name: String,
    pub kind: Kind,
    pub target: String,
}
#[derive(Deserialize, Serialize, Debug)]
pub struct Template {
    pub name: String,
    pub steps: Vec<String>,
    pub resources: Vec<String>,
}
#[derive(Deserialize, Serialize, Debug)]
pub struct Project {
    pub id: String,
    pub name: String,
    pub path: PathBuf,
    pub goal: String,
    pub acceptance: String,
    pub later: String,
    pub blocker: String,
    pub agent: String,
    pub stage: Stage,
    pub parent: Option<String>,
    pub steps: Vec<String>,
    pub completed: usize,
    pub resources: Vec<String>,
}

#[derive(Deserialize, Serialize, Debug)]
pub struct Idea {
    pub id: String,
    pub text: String,
}

#[derive(Deserialize, Serialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct Board {
    #[serde(default)]
    pub ideas: Vec<Idea>,
    pub revision: u64,
    next: u64,
    pub limit: usize,
    pub projects: Vec<Project>,
    pub resources: Vec<Resource>,
    pub templates: Vec<Template>,
    pub queue: Vec<Ticket>,
}
impl Default for Board {
    fn default() -> Self {
        Self {
            revision: 0,
            ideas: vec![],
            next: 1,
            limit: 3,
            projects: vec![],
            resources: vec![],
            templates: vec![],
            queue: vec![],
        }
    }
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum Edit {
    Note {
        text: String,
    },
    Attach {
        idea: String,
        project: String,
    },
    Discard {
        idea: String,
    },
    Create {
        idea: Option<String>,
        name: String,
        path: Option<PathBuf>,
        goal: String,
        steps: Vec<String>,
        #[serde(default)]
        resources: Vec<String>,
        #[serde(default)]
        agent: String,
    },
    Update {
        project: String,
        goal: String,
        acceptance: String,
        later: String,
        agent: String,
        blocker: String,
        steps: Vec<String>,
        resources: Vec<String>,
    },
    Start {
        project: String,
        goal: String,
    },
    Move {
        project: String,
        stage: Stage,
    },
    Merge {
        project: String,
        into: String,
    },
    Remove {
        project: String,
    },
    Limit {
        limit: usize,
    },
    Advance {
        project: String,
        step: usize,
    },
    Resource {
        name: String,
        kind: Kind,
        target: String,
    },
    Forget {
        resource: String,
    },
    Template {
        name: String,
        steps: Vec<String>,
        resources: Vec<String>,
    },
    DeleteTemplate {
        name: String,
    },
}

fn line(path: &Path, s: &str, max: usize) -> Result<()> {
    if s.is_empty() || s.trim() != s || s.chars().count() > max || s.chars().any(char::is_control) {
        return Err(invalid(
            path,
            format!("请填写 1 到 {max} 字的单行内容，首尾不要留空"),
        ));
    }
    Ok(())
}

fn canonical(path: &Path) -> Result<PathBuf> {
    if !path.is_absolute() {
        return Err(invalid(path, "请使用已有文件或目录的绝对路径"));
    }
    dunce::canonicalize(path).map_err(io_error(path))
}

impl Resource {
    fn register(home: &Home, kind: Kind, target: String) -> Result<String> {
        line(&home.root, &target, 2048)?;
        match kind {
            Kind::Software => {
                registry::info(home, &target)?;
                Ok(target)
            }
            Kind::Device => Ok(target),
            Kind::Skill if builtin::find(&target).is_some() => Ok(target),
            _ => {
                let mut path = canonical(Path::new(&target))?;
                if kind == Kind::Skill {
                    if path.is_dir() {
                        path = canonical(&path.join("SKILL.md"))?;
                    }
                    if !path.is_file()
                        || path.file_name().and_then(|s| s.to_str()) != Some("SKILL.md")
                    {
                        return Err(invalid(&path, "请选择含 SKILL.md 的目录或该文件"));
                    }
                }
                Ok(path.to_string_lossy().into_owned())
            }
        }
    }
}

impl Project {
    fn local_git(&self) -> Result<Option<std::process::Command>> {
        if !registry::checked_child(&self.path)?.is_some_and(|m| m.is_dir()) {
            return Err(invalid(&self.path, "项目目录不可用"));
        }
        if registry::checked_child(&self.path.join(".git"))?.is_none() {
            return Ok(None);
        }
        let mut git = std::process::Command::new("git");
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            git.creation_flags(0x08000000);
        }
        // 防止从启动 NeoFlow 的仓库继承索引、对象库或临时配置。
        for (key, _) in std::env::vars_os() {
            if key
                .to_string_lossy()
                .to_ascii_uppercase()
                .starts_with("GIT_")
            {
                git.env_remove(key);
            }
        }
        git.arg("-C")
            .arg(&self.path)
            .env("GIT_TERMINAL_PROMPT", "0")
            .args([
                "--no-pager",
                "--no-optional-locks",
                "--no-lazy-fetch",
                "--git-dir=.git",
                "-c",
                "core.fsmonitor=false",
                "-c",
                "core.hooksPath=/dev/null",
            ]);
        Ok(Some(git))
    }

    /// 仅展示登记目录自身的本地提交，不推算工作流进度。
    pub fn latest_commit(&self) -> Result<Option<String>> {
        let Some(mut git) = self.local_git()? else {
            return Ok(None);
        };
        let result = git
            .args([
                "log",
                "-1",
                "--no-show-signature",
                "--no-notes",
                "--no-patch",
                "--format=%cs %s",
                "--ignore-missing",
                "HEAD",
                "--",
            ])
            .output()
            .map_err(|e| invalid(&self.path, format!("无法启动 Git：{e}")))?;
        if !result.status.success() {
            return Err(invalid(
                &self.path,
                "无法读取本地 Git 提交，请检查仓库和 Git 版本",
            ));
        }
        let subject = String::from_utf8_lossy(&result.stdout);
        let text = subject.trim();
        Ok((!text.is_empty()).then(|| text.chars().take(200).collect()))
    }
}

impl Board {
    fn allocate(&mut self, prefix: &str) -> String {
        let id = format!("{prefix}{}", self.next);
        self.next += 1;
        id
    }
    fn index(&self, path: &Path, id: &str) -> Result<usize> {
        self.projects
            .iter()
            .position(|p| p.id == id)
            .ok_or_else(|| invalid(path, "找不到项目，请刷新"))
    }
    fn check_plan(&self, path: &Path, steps: &[String], ids: &[String]) -> Result<()> {
        if steps.is_empty() || steps.len() > 64 {
            return Err(invalid(path, "工作流应有 1 到 64 步"));
        }
        for s in steps {
            line(path, s, 120)?;
        }
        let mut seen = HashSet::new();
        for id in ids {
            if !seen.insert(id) || !self.resources.iter().any(|r| r.id == *id) {
                return Err(invalid(path, "资源缺失或重复，请重新选择"));
            }
        }
        Ok(())
    }
    fn busy(&self, id: &str) -> bool {
        self.queue.iter().any(|t| t.project == id)
    }
    fn has_children(&self, id: &str) -> bool {
        self.projects
            .iter()
            .any(|p| p.parent.as_deref() == Some(id))
    }
    fn check_limit(&self, path: &Path, limit: usize) -> Result<()> {
        if !(1..=99).contains(&limit)
            || self
                .projects
                .iter()
                .filter(|p| p.stage == Stage::Active)
                .count()
                > limit
        {
            return Err(invalid(
                path,
                "本轮项目超出上限，请先调整排期或提高上限（1–99）",
            ));
        }
        Ok(())
    }
    fn uses(&self, project: &str, resource: &str) -> bool {
        self.projects.iter().any(|p| {
            (p.id == project || p.parent.as_deref() == Some(project))
                && p.resources.iter().any(|id| id == resource)
        })
    }
    /// 指引实时解析资源路径。新项目中的入口文件只写项目 ID，避免公开仓库带入个人路径。
    pub fn brief(&self, id: &str) -> Result<String> {
        let p = &self.projects[self.index(Path::new("projects.json"), id)?];
        let mut text = format!(
            "# {}\n目标：{}\n验收：{}\n以后再做：{}\n阻塞：{}\n交接给：{}\n",
            p.name, p.goal, p.acceptance, p.later, p.blocker, p.agent
        );
        for (n, step) in p.steps.iter().enumerate() {
            let mark = if n < p.completed { "x" } else { " " };
            text.push_str(&format!("- [{mark}] {step}\n"));
        }
        for child in self
            .projects
            .iter()
            .filter(|c| c.parent.as_deref() == Some(id))
        {
            text.push_str(&format!("并入：{} · {}\n", child.name, child.goal));
        }
        for r in self.resources.iter().filter(|r| self.uses(id, &r.id)) {
            text.push_str(&format!(
                "- {} {:?} {} · {}\n",
                r.id, r.kind, r.name, r.target
            ));
            if r.kind == Kind::Skill
                && let Some(skill) = builtin::find(&r.target)
            {
                text.push_str(&format!("  {}\n", skill.guide));
            }
            if r.kind == Kind::Device {
                text.push_str(&format!("先执行 neoflow project borrow {id} {} SESSION，SESSION 用当前会话唯一标识替换。只有 position 为 0 才能独占使用。优先复用已有设备，完成并清理本项目测试数据后执行 neoflow project release TICKET SESSION。\n",r.id));
            }
        }
        text.push_str("开工按功能描述运行 `neoflow project experience search \"需求描述\"`，最多选三项，用 `neoflow project experience get 编号` 核对来源、适用条件和验证证据。收工用 record_reuse 记录结果或 save_experience 提交草稿；CLI 对应 neoflow project experience 的 reuse 和 save。\n");
        Ok(text)
    }
    fn take_idea(&mut self, root: &Path, id: &str) -> Result<Idea> {
        let index = self
            .ideas
            .iter()
            .position(|item| item.id == id)
            .ok_or_else(|| invalid(root, "想法已处理，请刷新"))?;
        Ok(self.ideas.remove(index))
    }
    fn apply(&mut self, home: &Home, change: Edit) -> Result<Option<PathBuf>> {
        let root = &home.root;
        match change {
            Edit::Note { text } => {
                line(root, &text, 200)?;
                let id = self.allocate("i");
                self.ideas.insert(0, Idea { id, text });
            }
            Edit::Discard { idea } => {
                self.take_idea(root, &idea)?;
            }
            Edit::Attach { idea, project } => {
                let text = self.take_idea(root, &idea)?.text;
                let i = self.index(root, &project)?;
                let p = &mut self.projects[i];
                if p.stage == Stage::Archived {
                    return Err(invalid(root, "请先恢复项目"));
                }
                if !p.later.is_empty() {
                    p.later.push('、');
                }
                p.later.push_str(&text);
                line(root, &p.later, 500)?;
            }
            Edit::Create {
                idea,
                name,
                path,
                goal,
                steps,
                resources,
                agent,
            } => {
                line(root, &name, 50)?;
                line(root, &goal, 200)?;
                if !agent.is_empty() {
                    line(root, &agent, 80)?;
                }
                self.check_plan(root, &steps, &resources)?;
                if let Some(id) = idea {
                    self.take_idea(root, &id)?;
                }
                let create = path.is_none();
                let path = match path {
                    Some(dir) => {
                        let existing = canonical(&dir)?;
                        if !existing.is_dir() {
                            return Err(invalid(&dir, "请选择已有项目目录"));
                        }
                        existing
                    }
                    None => store::project_dir(root, &name)?,
                };
                if self
                    .projects
                    .iter()
                    .any(|p| p.name.eq_ignore_ascii_case(&name) || p.path == path)
                {
                    return Err(invalid(root, "已登记同名或同目录的项目，请查看看板和归档"));
                }
                for r in self.resources.iter().filter(|r| resources.contains(&r.id)) {
                    Resource::register(home, r.kind, r.target.clone())?;
                }
                let id = self.allocate("p");
                self.projects.insert(
                    0,
                    Project {
                        id,
                        name,
                        path: path.clone(),
                        acceptance: goal.clone(),
                        goal,
                        steps,
                        resources,
                        agent,
                        later: String::new(),
                        blocker: String::new(),
                        parent: None,
                        completed: 0,
                        stage: Stage::Later,
                    },
                );
                if create {
                    return Ok(Some(path));
                }
            }
            Edit::Update {
                project,
                goal,
                acceptance,
                later,
                blocker,
                agent,
                steps,
                resources,
            } => {
                let i = self.index(root, &project)?;
                line(root, &goal, 200)?;
                for s in [&acceptance, &later, &blocker, &agent] {
                    if !s.is_empty() {
                        line(root, s, 500)?;
                    }
                }
                self.check_plan(root, &steps, &resources)?;
                for r in self.resources.iter().filter(|r| {
                    resources.contains(&r.id) && !self.projects[i].resources.contains(&r.id)
                }) {
                    Resource::register(home, r.kind, r.target.clone())?;
                }
                let p = &mut self.projects[i];
                if p.parent.is_some() {
                    return Err(invalid(root, "请先撤销合并再编辑来源项目"));
                }
                if !steps.starts_with(&p.steps[..p.completed])
                    || (p.stage == Stage::Active && steps.len() == p.completed)
                {
                    return Err(invalid(root, "已完成的步骤不可更改"));
                }
                if self.queue.iter().any(|t| {
                    t.project == project
                        && p.resources.contains(&t.resource)
                        && !resources.contains(&t.resource)
                }) {
                    return Err(invalid(root, "请先归还设备或取消排队"));
                }
                if p.stage == Stage::Done && steps.len() != p.steps.len() {
                    p.stage = Stage::Later;
                }
                p.goal = goal;
                p.acceptance = acceptance;
                p.later = later;
                p.agent = agent;
                p.blocker = blocker;
                p.steps = steps;
                p.resources = resources;
            }
            Edit::Start { project, goal } => {
                line(root, &goal, 200)?;
                let i = self.index(root, &project)?;
                let p = &mut self.projects[i];
                if !matches!(p.stage, Stage::Later | Stage::Active) || p.completed >= p.steps.len()
                {
                    return Err(invalid(root, "请先在看板恢复项目或添加下一步"));
                }
                if p.acceptance == p.goal {
                    p.acceptance.clone_from(&goal);
                }
                p.goal = goal;
                if p.stage == Stage::Later {
                    return self.apply(
                        home,
                        Edit::Move {
                            project,
                            stage: Stage::Active,
                        },
                    );
                }
            }
            Edit::Move { project, stage } => {
                let i = self.index(root, &project)?;
                if stage != self.projects[i].stage && stage != Stage::Active && self.busy(&project)
                {
                    return Err(invalid(root, "请先归还设备或取消排队"));
                }
                if let Some(parent) = &self.projects[i].parent
                    && self.busy(parent)
                {
                    return Err(invalid(root, "请先结束合并项目的设备借用"));
                }
                let mut p = self.projects.remove(i);
                if p.parent.is_some() && stage == Stage::Archived {
                    return Err(invalid(root, "请先恢复并入项目"));
                }
                p.stage = stage;
                p.parent = None;
                if stage == Stage::Done {
                    p.completed = p.steps.len();
                } else if stage != Stage::Archived && p.completed == p.steps.len() {
                    p.completed -= 1;
                }
                self.projects.insert(0, p);
                self.check_limit(root, self.limit)?;
            }
            Edit::Advance { project, step } => {
                let i = self.index(root, &project)?;
                let p = &mut self.projects[i];
                if p.stage != Stage::Active || step != p.completed || !p.blocker.is_empty() {
                    return Err(invalid(root, "请先核对当前步骤、排期和阻塞"));
                }
                p.completed += 1;
                if p.completed == p.steps.len() {
                    p.stage = Stage::Done;
                    if self.busy(&project) {
                        return Err(invalid(root, "结项前先归还设备"));
                    }
                }
            }
            Edit::Merge { project, into } => {
                let i = self.index(root, &project)?;
                let j = self.index(root, &into)?;
                if i == j
                    || self.has_children(&project)
                    || self.busy(&project)
                    || self.projects[i].stage == Stage::Archived
                    || self.projects[j].stage == Stage::Archived
                {
                    return Err(invalid(
                        root,
                        "请选两个独立项目，先处理来源项目的子项目和设备",
                    ));
                }
                self.projects[i].stage = Stage::Archived;
                self.projects[i].parent = Some(into);
            }
            Edit::Remove { project } => {
                let i = self.index(root, &project)?;
                let p = &self.projects[i];
                if p.stage != Stage::Archived || p.parent.is_some() || self.has_children(&project) {
                    return Err(invalid(root, "请先撤销合并并单独归档"));
                }
                self.projects.remove(i);
            }
            Edit::Limit { limit } => {
                self.check_limit(root, limit)?;
                self.limit = limit;
            }
            Edit::Resource { name, kind, target } => {
                line(root, &name, 80)?;
                let target = Resource::register(home, kind, target)?;
                if self.resources.iter().any(|r| {
                    r.name.eq_ignore_ascii_case(&name)
                        || (r.kind == kind && r.target.eq_ignore_ascii_case(&target))
                }) {
                    return Err(invalid(root, "该名称或资源已登记，请直接复用"));
                }
                let id = self.allocate("r");
                self.resources.push(Resource {
                    id,
                    name,
                    kind,
                    target,
                });
            }
            Edit::Forget { resource } => {
                if self
                    .projects
                    .iter()
                    .any(|p| p.resources.contains(&resource))
                    || self
                        .templates
                        .iter()
                        .any(|t| t.resources.contains(&resource))
                {
                    return Err(invalid(root, "还有项目或模板在引用该资源"));
                }
                self.resources.retain(|r| r.id != resource);
            }
            Edit::Template {
                name,
                steps,
                resources,
            } => {
                line(root, &name, 80)?;
                self.check_plan(root, &steps, &resources)?;
                self.templates.retain(|t| t.name != name);
                self.templates.push(Template {
                    name,
                    steps,
                    resources,
                });
            }
            Edit::DeleteTemplate { name } => self.templates.retain(|t| t.name != name),
        }
        Ok(None)
    }
}

pub fn edit(home: &Home, revision: Option<u64>, change: Edit) -> Result<Board> {
    let mut store = store::Store::open(home, revision)?;
    match &change {
        Edit::Create { resources, .. }
        | Edit::Template { resources, .. }
        | Edit::Update { resources, .. } => {
            discovery::bind(&store.home, &mut store.board, resources)?
        }
        _ => (),
    }
    let dir = store.board.apply(&store.home, change)?;
    store.commit(dir.as_deref())?;
    Ok(store.board)
}
