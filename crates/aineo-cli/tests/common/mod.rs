pub fn add_toggle(dir: &std::path::Path) {
    use std::io::Write;
    let mut f = std::fs::OpenOptions::new()
        .append(true)
        .open(dir.join("aineo.toml"))
        .unwrap();
    writeln!(
        f,
        r#"
[[config]]
id="ui"
path="config/ui.json"
[[setting]]
id="enabled"
label="启用"
config="ui"
key="enabled"
type="bool"
[[toggle]]
id="switch"
label="开关"
controls=["setting"]
setting="enabled"
"#
    )
    .unwrap();
}
