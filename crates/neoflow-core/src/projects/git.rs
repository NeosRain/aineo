use super::{Board, Project, Stage};
use crate::registry::{Result, invalid};
use serde::Serialize;

#[derive(Serialize)]
pub struct GitRow {
    pub id: String,
    pub name: String,
    pub status: Option<GitStatus>,
    pub error: Option<String>,
}

#[derive(Default, Serialize)]
pub struct GitStatus {
    pub branch: String,
    pub detached: bool,
    pub initial: bool,
    pub upstream: Option<String>,
    pub ahead: Option<usize>,
    pub behind: Option<usize>,
    pub changed: usize,
    pub conflicts: usize,
    pub files: Vec<GitFile>,
}

#[derive(Serialize)]
pub struct GitFile {
    pub path: String,
    pub code: String,
}

impl Board {
    pub fn git_overview(&self, project: Option<&str>) -> Vec<GitRow> {
        self.projects
            .iter()
            .filter(|p| match project {
                Some(id) => p.id == id,
                None => p.stage != Stage::Archived,
            })
            .map(|p| {
                let (status, error) = match p.git_status() {
                    Ok(status) => (status, None),
                    Err(e) => (None, Some(e.to_string())),
                };
                GitRow {
                    id: p.id.clone(),
                    name: p.name.clone(),
                    status,
                    error,
                }
            })
            .collect()
    }
}

impl Project {
    pub fn git_status(&self) -> Result<Option<GitStatus>> {
        let Some(mut git) = self.local_git()? else {
            return Ok(None);
        };
        let out = git
            .args([
                "status",
                "--porcelain=v2",
                "--branch",
                "--ahead-behind",
                "--untracked-files=normal",
                "--renames",
                "-z",
            ])
            .output()
            .map_err(|e| invalid(&self.path, format!("无法启动 Git：{e}")))?;
        if !out.status.success() {
            return Err(invalid(
                &self.path,
                "无法读取 Git 状态，请检查本地仓库和访问权限",
            ));
        }
        let bad = || invalid(&self.path, "Git 状态数据不完整");
        let mut status = GitStatus::default();
        // NUL 分隔让带空格、中文和换行的文件名保持完整。重命名的原路径占下一项。
        let output = String::from_utf8_lossy(&out.stdout);
        let mut records = output.split_terminator('\0');
        read_status(&mut records, &mut status).ok_or_else(bad)?;
        if status.branch.is_empty() {
            return Err(bad());
        }
        Ok(Some(status))
    }
}

fn read_status(
    records: &mut std::str::SplitTerminator<'_, char>,
    status: &mut GitStatus,
) -> Option<()> {
    while let Some(record) = records.next() {
        if let Some(head) = record.strip_prefix("# branch.head ") {
            status.detached = head == "(detached)";
            status.branch = head.into();
        } else if let Some(oid) = record.strip_prefix("# branch.oid ") {
            status.initial = oid == "(initial)";
        } else if let Some(upstream) = record.strip_prefix("# branch.upstream ") {
            status.upstream = Some(upstream.into());
        } else if let Some(counts) = record.strip_prefix("# branch.ab ") {
            let (ahead, behind) = counts.split_once(' ')?;
            status.ahead = ahead.strip_prefix('+')?.parse().ok();
            status.behind = behind.strip_prefix('-')?.parse().ok();
        } else if !record.starts_with("# ") {
            let (kind, rest) = record.split_once(' ')?;
            let (code, path) = match kind {
                "?" => ("??", rest.to_owned()),
                "1" | "2" | "u" => {
                    let (code, fields) = rest.split_once(' ')?;
                    let columns = match kind {
                        "1" => 7,
                        "2" => 8,
                        _ => 9,
                    };
                    let mut path = fields.splitn(columns, ' ').nth(columns - 1)?.to_owned();
                    if kind == "2" {
                        path = format!("{} → {path}", records.next()?)
                    }
                    if kind == "u" {
                        status.conflicts += 1
                    }
                    (code, path)
                }
                _ => return None,
            };
            status.changed += 1;
            if status.files.len() < 150 {
                status.files.push(GitFile {
                    code: code.into(),
                    path,
                })
            }
        }
    }
    Some(())
}
