//! 经验按内容和原件版本去重。看板锁串行化写入，截图单独存放，避免每次搜索读取图片。
mod search;
mod source;
pub use search::{export, search};
pub use source::{history, trace, viking};

use super::{Board, Project, store::Store};
use crate::{
    home::Home,
    prefs::{atomic_write, atomic_write_bytes},
    registry::{Result, checked_child, invalid, io_error},
};
use base64::prelude::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Draft {
    /// 已登记的来源项目 ID。
    pub project: String,
    pub title: String,
    /// 从使用者角度描述效果、行为和适用条件。
    pub summary: String,
    /// 可检索的同义表达，以空格或逗号分隔。
    #[serde(default)]
    pub keywords: String,
    /// 不适用的关键词，以空格或逗号分隔。
    #[serde(default)]
    pub exclude: String,
    /// 已登记仓库下的源码相对路径。未定位时留空。
    #[serde(default)]
    pub source: String,
    /// 函数、类或其他定位信息。
    #[serde(default)]
    pub symbol: String,
    /// 有使用证据的 Skill、依赖与环境。
    #[serde(default)]
    pub tools: String,
    #[serde(default)]
    pub verification: String,
    /// 设计取舍、被否决的方案及原因。
    #[serde(default)]
    pub notes: String,
    /// 会话或文档引用，仅保存定位线索。
    #[serde(default)]
    pub history: String,
    #[serde(default)]
    pub agent: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Reuse {
    pub id: String,
    /// 采用或放弃复用的目标项目 ID。
    pub project: String,
    pub adopted: bool,
    /// 适配结果或放弃原因。
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Outcome {
    #[serde(flatten)]
    pub event: Reuse,
    pub name: String,
    pub time: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Item {
    pub id: String,
    #[serde(flatten)]
    pub draft: Draft,
    pub name: String,
    pub created: String,
    pub version: source::Version,
    pub pictures: Vec<String>,
    pub approved: bool,
    pub reuse: Vec<Outcome>,
    #[serde(default, skip_deserializing, skip_serializing_if = "String::is_empty")]
    pub status: String,
}

fn project<'a>(board: &'a Board, id: &str) -> Result<&'a Project> {
    board
        .projects
        .iter()
        .find(|p| p.id == id)
        .ok_or_else(|| invalid(Path::new("projects.json"), "项目未登记，请刷新项目列表"))
}

fn read(root: &Path) -> Result<Vec<Item>> {
    let path = root.join("experience.json");
    if checked_child(&path)?.is_none() {
        return Ok(Vec::new());
    }
    serde_json::from_slice(&fs::read(&path).map_err(io_error(&path))?)
        .map_err(|e| invalid(&path, format!("经验库读取失败：{e}")))
}

fn load(home: &Home) -> Result<Vec<Item>> {
    if !home.root.try_exists().map_err(io_error(&home.root))? {
        return Ok(vec![]);
    }
    read(&dunce::canonicalize(&home.root).map_err(io_error(&home.root))?)
}

fn write(root: &Path, items: &[Item]) -> Result<()> {
    let path = root.join("experience.json");
    checked_child(&path)?;
    atomic_write(
        &path,
        &serde_json::to_string_pretty(items).map_err(|e| invalid(&path, e.to_string()))?,
    )
}

fn inspect(item: &mut Item, board: &Board) {
    item.status = match project(board, &item.draft.project) {
        Ok(p) => source::state(p, item).unwrap_or_else(|e| format!("需核对：{e}")),
        Err(_) => "项目已移除".into(),
    };
}

fn find(home: &Home, id: &str) -> Result<Item> {
    load(home)?
        .into_iter()
        .find(|i| i.id == id)
        .ok_or_else(|| invalid(&home.root, "找不到这条经验"))
}

pub fn get(home: &Home, id: &str) -> Result<Item> {
    let mut item = find(home, id)?;
    inspect(&mut item, &super::load(home)?);
    Ok(item)
}

fn picture_path(root: &Path, hash: &str) -> Result<PathBuf> {
    if hash.len() != 64 || !hash.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err(invalid(root, "无效截图编号"));
    }
    Ok(root.join(format!("experience-{hash}.png")))
}

pub fn images(home: &Home, id: &str) -> Result<Vec<String>> {
    let item = find(home, id)?;
    let root = dunce::canonicalize(&home.root).map_err(io_error(&home.root))?;
    item.pictures
        .iter()
        .map(|hash| {
            let path = picture_path(&root, hash)?;
            checked_child(&path)?;
            let bytes = fs::read(&path).map_err(io_error(&path))?;
            if hex::encode(Sha256::digest(&bytes)) != *hash {
                return Err(invalid(&path, "截图内容已变化"));
            }
            Ok(BASE64_STANDARD.encode(bytes))
        })
        .collect()
}

fn decode(root: &Path, images: Vec<String>) -> Result<Vec<Vec<u8>>> {
    if images.len() > 2 {
        return Err(invalid(root, "最多保存改前和改后两张图"));
    }
    images
        .into_iter()
        .map(|image| {
            if image.len() > 24 * 1024 * 1024 {
                return Err(invalid(root, "截图过大"));
            }
            let data = BASE64_STANDARD
                .decode(image)
                .map_err(|e| invalid(root, format!("图片解码失败：{e}")))?;
            if !data.starts_with(b"\x89PNG\r\n\x1a\n") {
                return Err(invalid(root, "请选择 PNG 截图"));
            }
            Ok(data)
        })
        .collect()
}

pub fn save(home: &Home, mut draft: Draft, images: Vec<String>) -> Result<Item> {
    draft.title = draft.title.trim().to_owned();
    draft.summary = draft.summary.trim().to_owned();
    draft.source = draft.source.trim().replace('\\', "/");
    if draft.title.is_empty() || draft.title.chars().count() > 100 || draft.summary.is_empty() {
        return Err(invalid(&home.root, "请填写名称（最多 100 字）和适用场景"));
    }
    if serde_json::to_vec(&draft)
        .map_err(|e| invalid(&home.root, e.to_string()))?
        .len()
        > 65536
    {
        return Err(invalid(&home.root, "单条经验应小于 64 KiB，请使用资料引用"));
    }
    let decoded = decode(&home.root, images)?;
    let store = Store::open(home, None)?;
    let root = &store.home.root;
    let p = project(&store.board, &draft.project)?;
    let version = source::snapshot(p, &draft.source)?;
    let pictures: Vec<_> = decoded
        .iter()
        .map(|b| hex::encode(Sha256::digest(b)))
        .collect();
    let payload = serde_json::to_vec(&(&draft, &version, &pictures))
        .map_err(|e| invalid(root, e.to_string()))?;
    let id = format!("e{}", &hex::encode(Sha256::digest(payload))[..24]);
    let mut items = read(root)?;
    if let Some(existing) = items.iter_mut().find(|v| v.id == id) {
        inspect(existing, &store.board);
        return Ok(existing.clone());
    }
    // 先写入不可变图片。清单是可见性的提交点，同内容的重试复用同一文件名。
    for (hash, data) in pictures.iter().zip(decoded) {
        let path = picture_path(root, hash)?;
        checked_child(&path)?;
        atomic_write_bytes(&path, &data)?;
    }
    let mut item = Item {
        id,
        draft,
        name: p.name.clone(),
        version,
        created: chrono::Utc::now().to_rfc3339(),
        pictures,
        approved: false,
        reuse: vec![],
        status: String::new(),
    };
    items.insert(0, item.clone());
    write(root, &items)?;
    inspect(&mut item, &store.board);
    Ok(item)
}

fn update(
    home: &Home,
    id: &str,
    apply: impl FnOnce(&Board, &mut Item) -> Result<()>,
) -> Result<Item> {
    let store = Store::open(home, None)?;
    let mut items = read(&store.home.root)?;
    let item = items
        .iter_mut()
        .find(|v| v.id == id)
        .ok_or_else(|| invalid(&home.root, "经验已不存在"))?;
    apply(&store.board, item)?;
    let mut result = item.clone();
    write(&store.home.root, &items)?;
    inspect(&mut result, &store.board);
    Ok(result)
}

pub fn approve(home: &Home, id: &str, approved: bool) -> Result<Item> {
    update(home, id, |_, item| {
        item.approved = approved;
        Ok(())
    })
}

pub fn record(home: &Home, mut event: Reuse) -> Result<Item> {
    event.note = event.note.trim().into();
    if event.note.is_empty() || event.note.len() > 8192 {
        return Err(invalid(&home.root, "请简要填写复用结果"));
    }
    update(home, &event.id.clone(), |board, item| {
        let p = project(board, &event.project)?;
        if !item.reuse.iter().any(|r| r.event == event) {
            item.reuse.push(Outcome {
                event,
                name: p.name.clone(),
                time: chrono::Utc::now().to_rfc3339(),
            });
        }
        Ok(())
    })
}
