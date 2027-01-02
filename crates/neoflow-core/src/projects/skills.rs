use super::{Board, Kind, Project, Resource, store};
use crate::{
    home::Home,
    registry::{Result, checked_child, invalid, io_error},
};
use serde::Serialize;
use std::{fs, io::Write, path::Path};

#[derive(Serialize)]
pub struct SkillReport {
    pub managed: bool,
    pub filled: usize,
    pub items: Vec<SkillStatus>,
    pub cli_warning: Option<String>,
}
#[derive(Serialize)]
pub struct SkillStatus {
    pub name: String,
    pub source: String,
    pub codex: String,
    pub claude: String,
}

pub(super) fn validate_id(dir: &Path, id: &str) -> Result<()> {
    if id.is_empty()
        || id.len() > 48
        || !id
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
    {
        return Err(invalid(dir, "技能编号无效"));
    }
    Ok(())
}

pub(super) fn entry_body(p: &Project, r: &Resource) -> Result<String> {
    let dir = &p.path;
    let name = format!("neoflow-{}", r.id);
    let description = serde_json::to_string(&format!("任务涉及「{}」时复用该技能。", r.name))
        .map_err(|e| invalid(dir, e.to_string()))?;
    let guide = if let Some(skill) = super::builtin::find(&r.target) {
        format!("{}\n\n参考资料：[延伸阅读]({})", skill.guide, skill.source)
    } else {
        format!(
            "在本项目运行 `neoflow project brief {}`，核对当前项目和资源编号 `{}`。读取该行对应的 SKILL.md，按原件说明完成任务，相对路径从原件目录解析。缺失、项目不匹配或已解除关联时停止使用该技能。",
            p.id, r.id
        )
    };
    Ok(format!(
        "---\nname: {name}\ndescription: {description}\n---\n\n{guide}\n"
    ))
}

fn managed(root: &Path, p: &Project) -> Result<bool> {
    if !checked_child(&p.path)?.is_some_and(|m| m.is_dir()) {
        return Err(invalid(&p.path, "项目目录已移动或缺失，请先核对目录"));
    }
    let projects = root.join("projects");
    if p.path.parent() != Some(projects.as_path()) || p.path.file_name() != Some(p.name.as_ref()) {
        return Ok(false);
    }
    checked_child(&projects)?;
    for name in ["AGENTS.md", "CLAUDE.md"] {
        let file = p.path.join(name);
        if !checked_child(&file)?.is_some_and(|m| m.is_file() && m.len() < 1024 * 1024) {
            return Ok(false);
        }
        let guide = fs::read_to_string(&file).map_err(io_error(&file))?;
        if guide.lines().next() != Some(&format!("# NeoFlow · {}", p.name))
            || !guide.contains(&format!("`neoflow project brief {}`", p.id))
        {
            return Ok(false);
        }
    }
    Ok(true)
}

fn source(r: &Resource) -> Result<&'static str> {
    if super::builtin::find(&r.target).is_some() {
        return Ok("内置");
    }
    let path = Path::new(&r.target);
    match checked_child(path)? {
        None => Ok("缺失"),
        Some(meta) if !meta.is_file() || meta.len() == 0 => Ok("原件无效"),
        Some(_) => {
            fs::File::open(path).map_err(io_error(path))?;
            Ok("就绪")
        }
    }
}

fn entry(
    dir: &Path,
    provider: &str,
    id: &str,
    body: &str,
    fill: bool,
    filled: &mut usize,
) -> Result<&'static str> {
    let mut folder = dir.to_path_buf();
    for part in [provider, "skills", &format!("neoflow-{id}")] {
        folder.push(part);
        match checked_child(&folder)? {
            Some(m) if m.is_dir() => (),
            Some(_) => return Ok("目录被占用"),
            None if !fill => return Ok("缺失"),
            None => {
                fs::create_dir(&folder).map_err(io_error(&folder))?;
                checked_child(&folder)?;
            }
        }
    }
    let file = folder.join("SKILL.md");
    if let Some(meta) = checked_child(&file)? {
        if !meta.is_file() || meta.len() > 1024 * 1024 {
            return Ok("已改动");
        }
        let data = fs::read_to_string(&file).map_err(io_error(&file))?;
        return Ok(if data.replace("\r\n", "\n") == body {
            "就绪"
        } else {
            "已改动"
        });
    }
    if !fill {
        return Ok("缺失");
    }
    let mut handle = fs::File::create_new(&file).map_err(io_error(&file))?;
    if let Err(err) = handle
        .write_all(body.as_bytes())
        .and_then(|_| handle.sync_all())
    {
        drop(handle);
        fs::remove_file(&file).map_err(io_error(&file))?;
        return Err(io_error(&file)(err));
    }
    *filled += 1;
    Ok("就绪")
}

fn cli_warning(root: &Path) -> Option<String> {
    let Ok(exe) = which::which("neoflow") else {
        return Some("PATH 中找不到 neoflow，请用本目录的 CLI 查询本机技能。".into());
    };
    if dunce::canonicalize(Home::from_env(&exe).root)
        .ok()
        .as_deref()
        != Some(root)
    {
        return Some("命令行指向另一个 NeoFlow 目录。请从当前安装目录运行配套 CLI，核对项目后再使用本机技能。".into());
    }
    None
}

fn inspect(root: &Path, board: &Board, id: &str, fill: bool) -> Result<SkillReport> {
    let p = &board.projects[board.index(root, id)?];
    let managed = managed(root, p)?;
    if fill && !managed {
        return Err(invalid(
            &p.path,
            "仅能补齐 NeoFlow 新建且保留原开工指引的项目",
        ));
    }
    let mut report = SkillReport {
        managed,
        filled: 0,
        items: Vec::new(),
        cli_warning: cli_warning(root),
    };
    for r in board
        .resources
        .iter()
        .filter(|r| r.kind == Kind::Skill && p.resources.contains(&r.id))
    {
        validate_id(&p.path, &r.id)?;
        let body = entry_body(p, r)?;
        let original = source(r);
        let can_fill = fill && matches!(original, Ok("就绪" | "内置"));
        let status = |result: Result<&str>| {
            result
                .map(str::to_owned)
                .unwrap_or_else(|e| format!("检查失败：{e}"))
        };
        let mut check = |provider| {
            status(entry(
                &p.path,
                provider,
                &r.id,
                &body,
                can_fill,
                &mut report.filled,
            ))
        };
        report.items.push(SkillStatus {
            name: r.name.clone(),
            source: status(original),
            codex: check(".agents"),
            claude: check(".claude"),
        });
    }
    Ok(report)
}

pub fn check_skills(home: &Home, id: &str) -> Result<SkillReport> {
    let root = dunce::canonicalize(&home.root).map_err(io_error(&home.root))?;
    inspect(&root, &super::load(home)?, id, false)
}

pub fn fill_skills(home: &Home, id: &str, revision: u64) -> Result<SkillReport> {
    let store = store::Store::open(home, Some(revision))?;
    inspect(&store.home.root, &store.board, id, true)
}
