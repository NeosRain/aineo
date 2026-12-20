//! 后台替换当前程序目录的两个 exe，结果交给下次打开的桌面。
mod helper;

use crate::{
    home::Home,
    registry::{Result, checked_child, invalid, io_error},
    updates::cache_dir,
};
use std::{env, fs};

pub fn start(home: &Home, relaunch: bool) -> Result<()> {
    let exe = env::current_exe().map_err(io_error(&home.root))?;
    let dir = exe
        .parent()
        .ok_or_else(|| invalid(&exe, "找不到 aineo 程序目录"))?;
    let cache = cache_dir(home)?;
    checked_child(&cache.join("self-update.json"))?;
    helper::spawn(dir, &cache, relaunch, None).map_err(|e| {
        invalid(
            &cache,
            format!("无法启动「{}」的 aineo 自我更新助手：{e}", dir.display()),
        )
    })?;
    Ok(())
}

#[derive(serde::Serialize, serde::Deserialize)]
pub struct Outcome {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    pub time: String,
}

pub fn take_result(home: &Home) -> Result<Option<Outcome>> {
    let path = cache_dir(home)?.join("self-update.json");
    if checked_child(&path)?.is_none() {
        return Ok(None);
    }
    let data = fs::read(&path).map_err(io_error(&path))?;
    let result = serde_json::from_slice(&data)
        .map_err(|e| invalid(&path, format!("aineo 自我更新结果损坏：{e}")))?;
    fs::remove_file(&path).map_err(io_error(&path))?;
    Ok(Some(result))
}
