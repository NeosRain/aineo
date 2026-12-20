use crate::registry::{Result, invalid};
use std::path::Path;
#[cfg(windows)]
mod windows;

#[cfg(windows)]
pub fn install(dir: &Path) -> Result<()> {
    install_with(&mut windows::Windows, dir)
}
#[cfg(windows)]
pub fn uninstall(dir: &Path) -> Result<()> {
    uninstall_with(&mut windows::Windows, dir)
}
#[cfg(windows)]
pub fn ensure_protocol(exe: &Path) -> Result<()> {
    ensure_with(&mut windows::Windows, exe)
}

#[cfg(test)]
mod tests;

#[derive(Clone, Debug, PartialEq)]
struct Protocol {
    name: Option<String>,
    marker: Option<String>,
    command: Option<String>,
}

impl Protocol {
    fn new(command: String) -> Self {
        Self {
            name: Some("URL:aineo".into()),
            marker: Some(String::new()),
            command: Some(command),
        }
    }

    fn points_to(&self, command: &str) -> bool {
        self.command
            .as_ref()
            .is_some_and(|s| s.to_lowercase() == command.to_lowercase())
    }
}

trait System {
    fn path(&self) -> Result<String>;
    fn set_path(&mut self, value: &str) -> Result<()>;
    fn protocol(&self) -> Result<Option<Protocol>>;
    fn set_protocol(&mut self, protocol: Option<&Protocol>) -> Result<()>;
    fn shortcut(&self) -> Result<Option<String>>;
    fn set_shortcut(&mut self, target: Option<&str>) -> Result<()>;
}

fn text(path: &Path) -> Result<&str> {
    path.to_str()
        .ok_or_else(|| invalid(path, "aineo 路径无法转换为文本"))
}

fn command(exe: &Path) -> Result<String> {
    Ok(format!(r#""{}" "%1""#, text(exe)?))
}

// 注册表的三个值可能只写入一部分。失败时连同原来缺失的值一起恢复。
fn change_protocol(sys: &mut dyn System, old: Option<&Protocol>, new: String) -> Result<()> {
    if let Err(e) = sys.set_protocol(Some(&Protocol::new(new))) {
        if let Err(undo) = sys.set_protocol(old) {
            return Err(invalid(
                Path::new("aineo"),
                format!("登记链接失败：{e}，恢复失败：{undo}"),
            ));
        }
        return Err(e);
    }
    Ok(())
}

fn ensure_with(sys: &mut dyn System, exe: &Path) -> Result<()> {
    let new = command(exe)?;
    let old = sys.protocol()?;
    if !old.as_ref().is_some_and(|p| p.points_to(&new)) {
        change_protocol(sys, old.as_ref(), new)?;
    }
    Ok(())
}

fn install_with(sys: &mut dyn System, dir: &Path) -> Result<()> {
    let exe = dir.join("aineo-desktop.exe");
    let target = text(&exe)?;
    let dir_name = text(dir)?;
    if dir_name.contains(';') {
        return Err(invalid(dir, "aineo 根目录不能包含 PATH 分隔符"));
    }
    let path = sys.path()?;
    let next = add_path(&path, dir_name);
    let old = sys.protocol()?;
    let new = command(&exe)?;
    let change = !old.as_ref().is_some_and(|p| p.points_to(&new));
    let shortcut = sys.shortcut()?;
    let mut wrote = false;
    let result: Result<()> = (|| {
        if let Some(value) = &next {
            sys.set_path(value)?;
        }
        if change {
            change_protocol(sys, old.as_ref(), new)?;
            wrote = true;
        }
        if !shortcut.is_some_and(|s| same(&s, target)) {
            sys.set_shortcut(Some(target))?;
        }
        Ok(())
    })();
    if let Err(error) = result {
        let mut errors = vec![format!("安装 aineo 入口失败：{error}")];
        if wrote && let Err(e) = sys.set_protocol(old.as_ref()) {
            errors.push(format!("恢复 aineo 链接失败：{e}"));
        }
        if next.is_some()
            && let Err(e) = sys.set_path(&path)
        {
            errors.push(format!("恢复 PATH 失败：{e}"));
        }
        return Err(invalid(dir, errors.join("；")));
    }
    Ok(())
}

fn uninstall_with(sys: &mut dyn System, dir: &Path) -> Result<()> {
    let exe = dir.join("aineo-desktop.exe");
    let target = text(&exe)?;
    let cmd = command(&exe)?;
    let path = (|| {
        if let Some(value) = remove_path(&sys.path()?, text(dir)?) {
            sys.set_path(&value)?;
        }
        Ok(())
    })();
    let protocol = sys.protocol().and_then(|old| {
        if old.is_some_and(|p| p.points_to(&cmd)) {
            sys.set_protocol(None)?;
        }
        Ok(())
    });
    let shortcut = sys.shortcut().and_then(|old| {
        if old.is_some_and(|s| same(&s, target)) {
            sys.set_shortcut(None)?;
        }
        Ok(())
    });
    let errors = [path, protocol, shortcut]
        .into_iter()
        .filter_map(|r| r.err())
        .map(|e| e.to_string())
        .collect::<Vec<_>>();
    if errors.is_empty() {
        Ok(())
    } else {
        Err(invalid(
            dir,
            format!("清理 aineo 入口失败：{}", errors.join("；")),
        ))
    }
}

fn same(a: &str, b: &str) -> bool {
    a.trim_end_matches('\\').to_lowercase() == b.trim_end_matches('\\').to_lowercase()
}

pub fn add_path(current: &str, dir: &str) -> Option<String> {
    if current.split(';').any(|item| same(item, dir)) {
        return None;
    }
    let separator = if current.is_empty() || current.ends_with(';') {
        ""
    } else {
        ";"
    };
    Some(format!("{current}{separator}{dir}"))
}

pub fn remove_path(current: &str, dir: &str) -> Option<String> {
    let next = current
        .split(';')
        .filter(|item| !same(item, dir))
        .collect::<Vec<_>>()
        .join(";");
    (next != current).then_some(next)
}
