use super::Board;
use crate::{
    home::Home,
    prefs::atomic_write,
    registry::{Result, checked_child, invalid, io_error},
};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

fn read(path: &Path) -> Result<Board> {
    if checked_child(path)?.is_none() {
        return Ok(Board::default());
    }
    let board: Board = serde_json::from_slice(&fs::read(path).map_err(io_error(path))?)
        .map_err(|e| invalid(path, format!("项目数据无法读取：{e}")))?;
    for p in &board.projects {
        board.check_plan(path, &p.steps, &p.resources)?;
        if p.completed > p.steps.len() || p.id.is_empty() || !p.path.is_absolute() {
            return Err(invalid(path, "项目记录不完整"));
        }
    }
    Ok(board)
}

pub fn load(home: &Home) -> Result<Board> {
    if !home.root.try_exists().map_err(io_error(&home.root))? {
        return Ok(Board::default());
    }
    let root = dunce::canonicalize(&home.root).map_err(io_error(&home.root))?;
    read(&root.join("projects.json"))
}

pub(super) struct Store {
    pub home: Home,
    pub board: Board,
    _guard: fs::File,
}
impl Store {
    pub fn open(home: &Home, revision: Option<u64>) -> Result<Self> {
        fs::create_dir_all(&home.root).map_err(io_error(&home.root))?;
        let root = dunce::canonicalize(&home.root).map_err(io_error(&home.root))?;
        let lock = root.join("projects.lock");
        checked_child(&lock)?;
        let guard = fs::File::options()
            .read(true)
            .append(true)
            .create(true)
            .open(&lock)
            .map_err(io_error(&lock))?;
        guard.lock().map_err(io_error(&lock))?;
        let path = root.join("projects.json");
        let board = read(&path)?;
        if revision.is_some_and(|r| r != board.revision) {
            return Err(invalid(&path, "项目数据已更新，请刷新再提交"));
        }
        Ok(Self {
            home: Home::new(root),
            board,
            _guard: guard,
        })
    }
    pub fn commit(&mut self, dir: Option<&Path>) -> Result<()> {
        self.board.revision += 1;
        let path = self.home.root.join("projects.json");
        let text =
            serde_json::to_string_pretty(&self.board).map_err(|e| invalid(&path, e.to_string()))?;
        let Some(dir) = dir else {
            return atomic_write(&path, &text);
        };
        let projects = self.home.root.join("projects");
        if checked_child(&projects)?.is_none() {
            fs::create_dir(&projects).map_err(io_error(&projects))?;
        }
        checked_child(&projects)?;
        fs::create_dir(dir).map_err(io_error(dir))?;
        checked_child(dir)?;
        let mut created = Vec::new();
        let mut folders = Vec::new();
        let result = (|| {
            let p = &self.board.projects[0];
            let skills: Vec<_> = self
                .board
                .resources
                .iter()
                .filter(|r| r.kind == super::Kind::Skill && p.resources.contains(&r.id))
                .collect();
            let mut instructions = format!(
                "# NeoFlow · {}\n\n初始目标：{}\n\n开工前运行 `neoflow project brief {}` 读取最新目标、步骤与共享资源，按需读取列出的 SKILL.md。使用现有环境和设备队列，缺少资源时先报告。个人路径只在本机解析。\n\n初始步骤\n\n{}\n",
                p.name,
                p.goal,
                p.id,
                p.steps
                    .iter()
                    .map(|s| format!("- {s}"))
                    .collect::<Vec<_>>()
                    .join("\n")
            );
            if !skills.is_empty() {
                instructions.push_str("\n## 共享 Skill\n\n按任务使用下列项目技能。内置适配指引可离线读取。本机引用通过上面的 brief 核对资源编号，以原件所在目录解析相对路径。已解除关联的技能请跳过。\n");
                for r in &skills {
                    if r.id.is_empty()
                        || r.id.len() > 48
                        || !r
                            .id
                            .bytes()
                            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
                    {
                        return Err(invalid(dir, "技能编号无效"));
                    }
                    instructions.push_str(&format!("- neoflow-{} · {}\n", r.id, r.name));
                }
                for provider in [".agents", ".claude"] {
                    let root = dir.join(provider);
                    let base = root.join("skills");
                    for folder in [root, base.clone()] {
                        fs::create_dir(&folder).map_err(io_error(&folder))?;
                        folders.push(folder.clone());
                        checked_child(&folder)?;
                    }
                    for r in &skills {
                        let name = format!("neoflow-{}", r.id);
                        let folder = base.join(&name);
                        fs::create_dir(&folder).map_err(io_error(&folder))?;
                        folders.push(folder.clone());
                        checked_child(&folder)?;
                        let description =
                            serde_json::to_string(&format!("任务涉及「{}」时复用该技能。", r.name))
                                .map_err(|e| invalid(dir, e.to_string()))?;
                        let guide = if let Some(skill) = super::builtin::find(&r.target) {
                            format!("{}\n\n参考资料：[延伸阅读]({})", skill.guide, skill.source)
                        } else {
                            format!(
                                "在本项目运行 `neoflow project brief {}`，核对当前项目和资源编号 `{}`。读取该行对应的 SKILL.md，按原件说明完成任务，相对路径从原件目录解析。缺失、项目不匹配或已解除关联时停止使用该技能。",
                                p.id, r.id
                            )
                        };
                        let body = format!(
                            "---\nname: {name}\ndescription: {description}\n---\n\n{guide}\n"
                        );
                        let file = folder.join("SKILL.md");
                        let mut handle = fs::File::create_new(&file).map_err(io_error(&file))?;
                        created.push(file.clone());
                        handle
                            .write_all(body.as_bytes())
                            .and_then(|_| handle.sync_all())
                            .map_err(io_error(&file))?;
                    }
                }
            }
            for name in ["AGENTS.md", "CLAUDE.md"] {
                let file = dir.join(name);
                let mut handle = fs::File::create_new(&file).map_err(io_error(&file))?;
                created.push(file.clone());
                handle
                    .write_all(instructions.as_bytes())
                    .and_then(|_| handle.sync_all())
                    .map_err(io_error(&file))?;
            }
            atomic_write(&path, &text)
        })();
        if let Err(err) = result {
            checked_child(&projects)?;
            checked_child(dir)?;
            for folder in &folders {
                checked_child(folder)?;
            }
            for file in created {
                fs::remove_file(&file).map_err(io_error(&file))?;
            }
            for folder in folders.into_iter().rev() {
                fs::remove_dir(&folder).map_err(io_error(&folder))?;
            }
            fs::remove_dir(dir).map_err(io_error(dir))?;
            return Err(err);
        }
        Ok(())
    }
}

pub(super) fn project_dir(root: &Path, name: &str) -> Result<PathBuf> {
    if name.contains(['\\', '/', ':', '<', '>', '"', '|', '?', '*'])
        || name.ends_with('.')
        || name.starts_with('.')
    {
        return Err(invalid(root, "请使用普通文件夹名称"));
    }
    let base = root.join("projects");
    checked_child(&base)?;
    let path = base.join(name);
    if checked_child(&path)?.is_some() {
        return Err(invalid(&path, "目录已存在，请使用登记已有项目"));
    }
    Ok(path)
}
