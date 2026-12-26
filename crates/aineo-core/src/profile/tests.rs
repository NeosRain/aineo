use super::*;
use crate::{activity, backup, fixtures::*, settings};
use serde_json::json;
use std::fs;

const OTHER: &str = r#"
[[setting]]
id="size"
config="data"
key="size"
label="大小"
type="number"
min=1
max=10
[[setting]]
id="mode"
config="data"
key="mode"
label="模式"
type="select"
options=[{value="auto",label="自动"}]
"#;
const RAW_DATA: &str = r#"{"visible":true,"size":2,"mode":"auto","extra":"keep"}"#;
fn sample(extra: &str) -> (tempfile::TempDir, crate::home::Home, std::path::PathBuf) {
    let (tmp, h, d) = app(&format!("{BOOL}{OTHER}{extra}"));
    fs::write(d.join("config/data.json"), RAW_DATA).unwrap();
    (tmp, h, d)
}
fn plan(text: &str) -> Profile {
    toml::from_str(&format!(
        "version=1\napp='demo'\nname='示例'\ndescription=''\n[settings]\n{text}"
    ))
    .unwrap()
}
#[test]
fn yaml方案套用() {
    // 场景：导出 YAML 配置方案后改动多个值，套用时恢复设置并保留未声明的值
    let (_tmp, h, d) = app(&format!("{BOOL}{OTHER}").replace(".json", ".yml"));
    let path = d.join("config/data.yml");
    fs::write(&path, "visible: true\nsize: 2\nmode: auto\n").unwrap();
    let profile = parse(&export(&h, "demo", "测试", "", None).unwrap()).unwrap();
    assert_eq!(profile.settings["size"], 2);
    assert_eq!(profile.toggles["show"], true);
    fs::write(&path, "visible: false\nsize: 10\nmode: auto\nextra: ''\n").unwrap();
    apply(&h, "demo", &profile).unwrap();
    assert_eq!(
        fs::read_to_string(path).unwrap(),
        "visible: true\nsize: 2\nmode: auto\nextra: ''\n"
    );
}

#[test]
fn 导出全部设置项() {
    // 场景：声明 API 和设置项时，只导出设置值和配置型开关，不携带连接或凭据
    let (_tmp, h, _) = sample("[api]\nkey_env='DEMO_KEY'\n");
    let text = export(&h, "demo", "测试", "说明", None).unwrap();
    let doc: toml::Table = toml::from_str(&text).unwrap();
    assert_eq!(doc.len(), 6);
    assert_eq!(
        serde_json::to_value(&doc["settings"]).unwrap(),
        json!({"visible":true,"size":2,"mode":"auto"})
    );
    assert_eq!(doc["toggles"]["show"].as_bool(), Some(true));
    assert!(!text.contains("key") && !text.contains("connection") && !text.contains("DEMO_KEY"));
    let one = export(&h, "demo", "测试", "", Some(vec!["show".into()])).unwrap();
    assert!(!one.contains("visible") && one.contains("show"));
}
#[test]
fn 运行状态开关不导出() {
    // 场景：有进程、自启及组合开关，导出时排除它们
    let (_tmp, h, _) = sample(&format!(
        r#"{}
[[toggle]]
id="startup"
label="自启"
controls=["autostart"]
autostart={{schtask="demo"}}
[[toggle]]
id="combo"
label="组合"
controls=["setting","process"]
setting="visible"
"#,
        crate::toggle::tests::PROCESS
    ));
    let text = export(&h, "demo", "演示", "", None).unwrap();
    assert!(!text.contains("power") && !text.contains("startup") && !text.contains("combo"));
}
#[test]
fn 预览对比() {
    // 场景：值有相同和不同，预览展示两端和状态，不写入
    let (_tmp, h, _) = sample("");
    let rows = preview(&h, "demo", &plan("size=3\nvisible=true")).unwrap();
    assert_eq!(rows[0].key, "size");
    assert_eq!(rows[0].label, "大小");
    assert_eq!(rows[0].current, 2);
    assert_eq!(rows[0].wanted, 3);
    assert_eq!(rows[0].status, "change");
    assert_eq!(rows[1].status, "same");
    assert_eq!(settings::read_raw(&h, "demo", "data").unwrap(), RAW_DATA);
}
#[test]
fn 套用并备份() {
    // 场景：同一文件同时修改设置和开关，只备份一次并记一条动态
    let (_tmp, h, d) = sample("");
    apply(&h, "demo", &plan("size=4\n[toggles]\nshow=false")).unwrap();
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&settings::read_raw(&h, "demo", "data").unwrap())
            .unwrap(),
        json!({"visible":false,"size":4,"mode":"auto","extra":"keep"})
    );
    assert_eq!(backup::list(&h, "demo", "data").unwrap().len(), 1);
    let records = activity::recent(&h, 10).unwrap();
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].action, "apply_profile");
    let undo: serde_json::Value =
        serde_json::from_slice(&fs::read(d.join("profile-undo.json")).unwrap()).unwrap();
    assert_eq!(undo["toggles"]["show"], true);
}
#[test]
fn 跳过不合法的项() {
    // 场景：未知、类型错误、越界和非法选项给出原因，合法开关仍套用
    let (_tmp, h, _) = sample("");
    let p = plan("absent=true\nmode='bad'\nsize=11\nvisible=0\n[toggles]\nshow=false");
    let rows = preview(&h, "demo", &p).unwrap();
    assert_eq!(rows.len(), 5);
    for row in &rows[..4] {
        assert_eq!(row.status, "skip");
        assert!(row.reason.as_ref().is_some_and(|r| !r.is_empty()));
    }
    apply(&h, "demo", &p).unwrap();
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&settings::read_raw(&h, "demo", "data").unwrap())
            .unwrap(),
        json!({"visible":false,"size":2,"mode":"auto","extra":"keep"})
    );
}
#[test]
fn 撤回最近一次() {
    // 场景：套用后撤回，恢复原文，再次撤回明确报错
    let (_tmp, h, _) = sample("");
    apply(&h, "demo", &plan("size=3\n[toggles]\nshow=false")).unwrap();
    undo(&h, "demo").unwrap();
    assert_eq!(settings::read_raw(&h, "demo", "data").unwrap(), RAW_DATA);
    assert_eq!(activity::recent(&h, 1).unwrap()[0].action, "undo_profile");
    assert!(
        undo(&h, "demo")
            .unwrap_err()
            .to_string()
            .contains("没有可撤回的方案")
    );
}
#[test]
fn 候选软件() {
    // 场景：原软件未安装，排除零重合，按共同设置数降序
    let (_tmp, h, _) = sample("");
    for (id, extra) in [("abc", BOOL), ("none", "")] {
        let d = h.apps_dir().join(id);
        fs::create_dir(&d).unwrap();
        fs::write(
            d.join("aineo.toml"),
            format!("{}{extra}", BASE.replace("demo", id)),
        )
        .unwrap();
    }
    let mut p = plan("size=3\nvisible=true");
    p.app = "missing".into();
    assert_eq!(candidates(&h, &p), ["demo", "abc"]);
}
const SECOND: &str = r#"
[[config]]
id="second"
path="config/second.json"
[[setting]]
id="other"
config="second"
key="other"
label="其他"
type="bool"
"#;
#[test]
fn 中途失败全部回滚() {
    // 场景：第二个配置的备份路径被占用，首个已写文件回原文且无撤回记录
    let (_tmp, h, d) = sample(SECOND);
    fs::write(d.join("config/second.json"), "{}").unwrap();
    fs::create_dir(d.join("backups")).unwrap();
    fs::write(d.join("backups/second"), "blocked").unwrap();
    assert!(apply(&h, "demo", &plan("size=3\nother=true")).is_err());
    assert_eq!(backup::list(&h, "demo", "data").unwrap().len(), 1);
    assert_eq!(settings::read_raw(&h, "demo", "data").unwrap(), RAW_DATA);
    assert!(!d.join("profile-undo.json").exists());
}

#[test]
fn 后一次套用失败仍能撤回前一次() {
    // 场景：仅保留一份备份，后一次套用失败后仍可撤回前一次
    let (_tmp, h, d) = sample(SECOND);
    crate::prefs::set_backup_keep(&h, 1).unwrap();
    apply(&h, "demo", &plan("size=4")).unwrap();
    fs::write(d.join("config/second.json"), "{}").unwrap();
    fs::write(d.join("backups/second"), "blocked").unwrap();
    assert!(apply(&h, "demo", &plan("size=3\nother=true")).is_err());
    undo(&h, "demo").unwrap();
    assert_eq!(settings::read_raw(&h, "demo", "data").unwrap(), RAW_DATA);
}
#[test]
fn 动态写入失败恢复原状() {
    // 场景：动态文件无法追加时，已有文件、新建文件和撤回记录都恢复原状
    let (_tmp, h, d) = sample(SECOND);
    fs::create_dir(h.root.join("activity.jsonl")).unwrap();
    assert!(apply(&h, "demo", &plan("size=3\nother=true")).is_err());
    assert_eq!(settings::read_raw(&h, "demo", "data").unwrap(), RAW_DATA);
    assert!(!d.join("config/second.json").exists());
    assert!(!d.join("profile-undo.json").exists());
}
#[test]
fn 撤回新建文件并保护后续编辑() {
    // 场景：新增的配置文件若已被修改，撤回不能误删，原样时才可还原到不存在
    let (_tmp, h, d) = sample(SECOND);
    apply(&h, "demo", &plan("size=4\nother=true")).unwrap();
    let path = d.join("config/second.json");
    let text = fs::read_to_string(&path).unwrap();
    fs::write(&path, "{}").unwrap();
    assert!(undo(&h, "demo").is_err());
    assert_eq!(fs::read_to_string(&path).unwrap(), "{}");
    fs::write(&path, text).unwrap();
    undo(&h, "demo").unwrap();
    assert!(!path.exists());
    assert_eq!(settings::read_raw(&h, "demo", "data").unwrap(), RAW_DATA);
}

#[test]
fn 连接方式可分享但凭据和接口连接不可分享() {
    // 场景：普通连接方式、API Key 和 API 连接同在软件配置中，仅分享连接方式
    let (_tmp, h, d) = sample(
        r#"
[[setting]]
id="connection-mode"
config="data"
key="connection.mode"
label="连接方式"
type="text"
[[setting]]
id="access"
config="data"
key="api_key"
label="密钥"
type="text"
[[setting]]
id="api-connection"
config="data"
key="service"
label="接口"
type="text"
"#,
    );
    fs::write(
        d.join("config/data.json"),
        r#"{"connection":{"mode":"wired"},"api_key":"excluded","service":"excluded"}"#,
    )
    .unwrap();
    let text = export(&h, "demo", "测试", "", None).unwrap();
    assert!(!text.contains("excluded"));
    assert_eq!(parse(&text).unwrap().settings["connection-mode"], "wired");
    let rows = preview(&h, "demo", &plan("access='ignored'")).unwrap();
    assert_eq!(rows[0].current, serde_json::Value::Null);
    assert_eq!(rows[0].status, "skip");
}

#[test]
fn 同一文件的不同声明也合并备份() {
    // 场景：两个配置 ID 指向同一文件，修改后只有一份备份，撤回恢复原文
    let (_tmp, h, _) = sample(&SECOND.replace("second.json", "data.json"));
    apply(&h, "demo", &plan("size=5\nother=true")).unwrap();
    assert_eq!(
        backup::list(&h, "demo", "data").unwrap().len()
            + backup::list(&h, "demo", "second").unwrap().len(),
        1
    );
    undo(&h, "demo").unwrap();
    assert_eq!(settings::read_raw(&h, "demo", "data").unwrap(), RAW_DATA);
}

#[test]
fn 快捷键可以导出再套用() {
    // 场景：导出含两组快捷键的方案，改掉后套用，恢复原来的两组
    let (_tmp, h, d) = sample(
        "[[setting]]\nid='shot'\nlabel='截图'\nconfig='data'\nkey='shot'\ntype='hotkey'\nhotkey_format='portable-list'\n",
    );
    let path = d.join("config/data.json");
    fs::write(
        &path,
        r#"{"shot":[{"portable":"F9"},{"portable":"Ctrl+F1"}]}"#,
    )
    .unwrap();
    let profile = parse(&export(&h, "demo", "测试", "", None).unwrap()).unwrap();
    assert_eq!(profile.settings["shot"], json!(["F9", "Ctrl+F1"]));
    fs::write(&path, r#"{"shot":[]}"#).unwrap();
    apply(&h, "demo", &profile).unwrap();
    let saved: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap();
    assert_eq!(
        saved["shot"],
        json!([{"portable":"F9"},{"portable":"Ctrl+F1"}])
    );
}
