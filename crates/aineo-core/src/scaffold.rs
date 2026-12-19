use crate::{
    guide,
    home::Home,
    id::{is_valid_id, registration_id},
    registry::{self, App, Result, invalid, io_error},
};
use std::{fs, io::Write};

const TEMPLATE: &str = r#"
[run]
program = "main.exe" # 改成实际入口
cwd = "app"
[source]
kind = "copy"

# [[config]]
# id = "ui"
# path = "config/ui.json"
# [[setting]]
# id = "visible"
# label = "显示"
# type = "bool"
# config = "ui"
# key = "visible"
# [[toggle]]
# id = "show"
# label = "显示"
# controls = ["setting"]
# setting = "visible"
# [[action]]
# id = "check"
# label = "检查"
# args = ["--check"]
"#;

pub fn new_app(home: &Home, name: &str) -> Result<App> {
    let id = registration_id(name);
    if !is_valid_id(&id) {
        return Err(invalid(&home.root, "无法从名字生成合法的软件 ID"));
    }
    let dir = registry::ensure_apps(&home.root, None)?.join(&id);
    fs::create_dir(&dir).map_err(|e| {
        if e.kind() == std::io::ErrorKind::AlreadyExists {
            invalid(&dir, "软件 ID 已存在，不覆盖")
        } else {
            io_error(&dir)(e)
        }
    })?;
    let result = (|| {
        for sub in ["app", "config", "logs"] {
            let p = dir.join(sub);
            fs::create_dir(&p).map_err(io_error(&p))?;
        }
        let text = format!(
            "id = \"{id}\"\nname = {}\n{TEMPLATE}",
            toml_edit::Value::from(name)
        );
        for (file, content) in [("AINEO.md", guide::GUIDE), ("aineo.toml", &text)] {
            let p = dir.join(file);
            fs::File::create_new(&p)
                .and_then(|mut f| f.write_all(content.as_bytes()))
                .map_err(io_error(&p))?;
        }
        registry::info(home, &id)
    })();
    if let Err(error) = &result
        && let Err(cleanup) = registry::remove_tree(&dir)
    {
        return Err(invalid(&dir, format!("{error}；清理失败：{cleanup}")));
    }
    result
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn 新建软件生成可识别的文件夹() {
        // 场景：用中文名称创建软件，扫描识别拼音 ID 且含接入规范
        let tmp = tempfile::tempdir().unwrap();
        let h = Home::new(tmp.path());
        new_app(&h, "刷题助手").unwrap();
        let scan = registry::scan(&h);
        assert_eq!(scan.apps[0].manifest.id, "shuatizhushou");
        let dir = h.apps_dir().join("shuatizhushou");
        for sub in ["app", "config", "logs"] {
            assert!(dir.join(sub).is_dir());
        }
        assert_eq!(
            fs::read_to_string(dir.join("AINEO.md")).unwrap(),
            crate::guide::GUIDE
        );
    }
    #[test]
    fn 重名不覆盖() {
        // 场景：ID 已被占用，创建失败且原文件不变
        let tmp = tempfile::tempdir().unwrap();
        let h = Home::new(tmp.path());
        new_app(&h, "demo").unwrap();
        let path = h.apps_dir().join("demo/aineo.toml");
        fs::write(&path, "keep").unwrap();
        assert!(new_app(&h, "Demo").is_err());
        assert_eq!(fs::read_to_string(path).unwrap(), "keep");
    }
}
