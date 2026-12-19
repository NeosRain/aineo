use crate::home::Home;
use std::fs;

pub const BASE: &str = r#"id="demo"
name="样例"
[run]
program="demo.exe"
cwd="app"
[source]
kind="copy"
"#;
pub const RAW: &str = r#"
[[config]]
id="data"
path="config/data.json"
"#;
pub const BOOL: &str = r#"
[[config]]
id="data"
path="config/data.json"
[[setting]]
id="visible"
config="data"
label="显示"
type="bool"
key="visible"
[[toggle]]
id="show"
label="显示"
controls=["setting"]
setting="visible"
"#;

pub fn app(extra: &str) -> (tempfile::TempDir, Home, std::path::PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let home = Home::new(tmp.path());
    let dir = home.apps_dir().join("demo");
    fs::create_dir_all(dir.join("app")).unwrap();
    fs::create_dir(dir.join("config")).unwrap();
    fs::write(dir.join("aineo.toml"), format!("{BASE}{extra}")).unwrap();
    (tmp, home, dir)
}
