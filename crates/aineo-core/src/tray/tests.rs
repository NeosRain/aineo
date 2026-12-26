use super::*;

#[test]
fn 托盘显示更新数() {
    // 场景：软件和 aineo 合计有两个更新，菜单顶部提示总数，没有则隐藏。
    assert_eq!(update_label(2).as_deref(), Some("有 2 个更新"));
    assert_eq!(update_label(0), None);
}
use crate::{
    fixtures::*,
    launch,
    toggle::tests::{Fake, PROCESS},
};
use std::{cell::RefCell, fs};

const ACTION: &str = r#"
[[action]]
id="reset"
label="重置"
args=["--reset"]
"#;
fn sample(adapted: bool, running: bool) -> TrayApp {
    let (_tmp, h, dir) = app("");
    let prefix = if adapted { "tray=true\n" } else { "" };
    fs::write(
        dir.join("aineo.toml"),
        format!("{prefix}{BASE}{PROCESS}{ACTION}"),
    )
    .unwrap();
    menu_with_host(&h, &Fake::new(running, false))
        .pop()
        .unwrap()
}
#[test]
fn 适配软件菜单完整() {
    // 场景：已适配的软件有开关和操作，菜单按顺序展示，全部可用
    let a = sample(true, false);
    assert!(a.adapted && !a.running);
    assert_eq!(a.name, "样例");
    assert_eq!(
        a.items.iter().map(|i| i.label.as_str()).collect::<Vec<_>>(),
        ["启动", "运行", "重置", "打开详情"]
    );
    assert!(a.items.iter().all(|i| i.enabled));
    assert!(matches!(
        a.items[1].kind,
        ItemKind::Toggle { checked: false, .. }
    ));
}
#[test]
fn 未适配软件功能灰显() {
    // 场景：未适配软件正在运行，仅停止和打开详情可用
    let a = sample(false, true);
    assert!(!a.adapted && a.running);
    assert_eq!(a.name, "样例（未适配）");
    assert_eq!(a.items[0].label, "停止");
    assert_eq!(
        a.items.iter().map(|i| i.enabled).collect::<Vec<_>>(),
        [true, false, false, true]
    );
}
#[test]
fn 有界面的软件总在托盘列出() {
    // 场景：未托管、未运行且只有界面时，第一项是可用的打开界面。
    let (_tmp, h, _) = app("[ui]\nurl='http://localhost/'");
    let a = menu_with_host(&h, &Fake::new(false, false)).pop().unwrap();
    assert!(!a.running && !a.adapted);
    assert_eq!(a.items[0].label, "打开界面");
    assert!(a.items[0].enabled);
    assert_eq!(
        serde_json::to_value(&a.items[0]).unwrap()["kind"],
        "open_ui"
    );
}
#[test]
fn 无功能且未运行不列出() {
    // 场景：仅有设置项且未运行的软件不出现在托盘
    let (_tmp, h, _) = app(BOOL.split("[[toggle]]").next().unwrap());
    assert!(menu_with_host(&h, &Fake::new(false, false)).is_empty());
}
#[test]
fn 开关与单选状态() {
    // 场景：组合开关只开启设置部分时不打勾，布尔项打勾，单选只选当前值
    let (_tmp, h, dir) = app("");
    let extra = BOOL.replace(r#"["setting"]"#, r#"["setting","process"]"#);
    fs::write(
        dir.join("aineo.toml"),
        format!(
            r#"tray=true
{BASE}{extra}
[[setting]]
id="mode"
label="模式"
config="data"
type="select"
key="mode"
options=[{{value=1,label="慢"}},{{value=2,label="快"}},{{value=2,label="同值"}}]
"#
        ),
    )
    .unwrap();
    fs::write(dir.join("config/data.json"), r#"{"visible":true,"mode":2}"#).unwrap();
    let items = menu_with_host(&h, &Fake::new(false, false))
        .pop()
        .unwrap()
        .items;
    assert_eq!(items[1].label, "显示（部分开启）");
    assert!(matches!(
        items[1].kind,
        ItemKind::Toggle { checked: false, .. }
    ));
    assert!(matches!(
        items[2].kind,
        ItemKind::Bool { checked: true, .. }
    ));
    let ItemKind::Select { options, .. } = &items[3].kind else {
        panic!("缺少单选菜单")
    };
    assert_eq!(
        options
            .iter()
            .map(|o| (&*o.label, o.checked))
            .collect::<Vec<_>>(),
        [("慢", false), ("快", true), ("同值", false)]
    );
}
#[test]
fn 托管软件注入环境变量() {
    // 场景：通过实际启动读取子进程环境，只有声明托管的软件收到标志
    let (_tmp, h, dir) = app("");
    #[cfg(windows)]
    let run = r#"program='cmd.exe'
args=['/d','/c','>flag echo %AINEO_TRAY%']"#;
    #[cfg(not(windows))]
    let run = r#"program='/bin/sh'
args=['-c','echo "$AINEO_TRAY" >flag']"#;
    for prefix in ["tray=true\n", ""] {
        fs::write(
            dir.join("aineo.toml"),
            format!("{prefix}{}", BASE.replace("program=\"demo.exe\"", run)),
        )
        .unwrap();
        launch::launch(&h, "demo", launch::Mode::Wait).unwrap();
        let flag = fs::read_to_string(dir.join("app/flag")).unwrap();
        assert_eq!(flag.trim() == "1", !prefix.is_empty());
    }
}

#[derive(Default)]
pub(crate) struct Icons(RefCell<Option<Vec<Icon>>>);
impl Host for Icons {
    fn icons(&self) -> Result<Option<Vec<Icon>>> {
        Ok(self.0.borrow().clone())
    }
    fn promote(&self, key: &str, value: Option<u32>) -> Result<()> {
        self.0
            .borrow_mut()
            .as_mut()
            .unwrap()
            .iter_mut()
            .find(|i| i.key == key)
            .unwrap()
            .promoted = value;
        Ok(())
    }
}
#[test]
fn 收进溢出区并可恢复() {
    // 场景：Program Files GUID 与大小写不同的路径匹配，反复开启不覆盖原值，关闭和卸载都恢复
    let (_tmp, h, dir) = app("");
    let pf = std::env::var("ProgramFiles").unwrap_or_else(|_| "C:/Program Files".into());
    fs::write(
        dir.join("aineo.toml"),
        BASE.replace("cwd=\"app\"", &format!("cwd='{pf}'")),
    )
    .unwrap();
    let host = Icons(RefCell::new(Some(vec![Icon {
        key: "12".into(),
        exe: r"{6D809377-6AF0-444B-8957-A3773F02200E}\DEMO.EXE".into(),
        promoted: Some(1),
    }])));
    let value = || host.0.borrow().as_ref().unwrap()[0].promoted;
    assert!(!fold_status(&h, &host, "demo").unwrap().folded);
    for teardown in [None, Some(false), Some(true)] {
        fold(&h, &host, "demo", true).unwrap();
        assert_eq!(value(), Some(0));
        assert!(dir.join("tray.json").is_file());
        fold(&h, &host, "demo", true).unwrap();
        if let Some(restore) = teardown {
            crate::migrate::tests::teardown_with_tray(&h, restore, &host).unwrap();
        } else {
            fold(&h, &host, "demo", false).unwrap();
        }
        assert_eq!(value(), Some(1));
        assert!(!dir.join("tray.json").exists());
    }
}
#[test]
fn 只还原仍匹配的图标并保留缺失值() {
    // 场景：多个匹配图标中有缺省值和复用的子键，查询失败保留记录，再次关闭只还原仍匹配的图标
    let (_tmp, h, dir) = app("");
    let exe = registry::canonicalize(&dir)
        .unwrap()
        .join("app/demo.exe")
        .display()
        .to_string();
    let host = Icons(RefCell::new(Some(vec![
        Icon {
            key: "1".into(),
            exe: exe.clone(),
            promoted: None,
        },
        Icon {
            key: "2".into(),
            exe: exe.clone(),
            promoted: Some(1),
        },
        Icon {
            key: "3".into(),
            exe: format!("{exe}.other"),
            promoted: Some(1),
        },
    ])));
    fold(&h, &host, "demo", true).unwrap();
    let mut icons = host.0.take().unwrap();
    assert_eq!(
        icons.iter().map(|i| i.promoted).collect::<Vec<_>>(),
        [Some(0), Some(0), Some(1)]
    );
    assert!(fold(&h, &host, "demo", false).is_err());
    assert!(dir.join("tray.json").exists());
    icons[1].exe = "other.exe".into();
    host.0.replace(Some(icons));
    fold(&h, &host, "demo", false).unwrap();
    assert_eq!(
        host.0
            .take()
            .unwrap()
            .iter()
            .map(|i| i.promoted)
            .collect::<Vec<_>>(),
        [None, Some(0), Some(1)]
    );
}
#[test]
fn 适配软件不允许收起() {
    // 场景：已声明托管的软件请求收进溢出区，拒绝操作且不创建记录
    let (_tmp, h, dir) = app("");
    fs::write(dir.join("aineo.toml"), format!("tray=true\n{BASE}")).unwrap();
    assert!(
        fold(&h, &Icons(RefCell::new(None)), "demo", true)
            .unwrap_err()
            .to_string()
            .contains("已适配")
    );
    assert!(!dir.join("tray.json").exists());
}
#[test]
#[allow(non_snake_case)]
fn 非Win11不支持收起() {
    // 场景：没有 NotifyIconSettings 时返回可显示的不支持原因
    let (_tmp, h, _) = app("");
    let status = fold_status(&h, &Icons(RefCell::new(None)), "demo").unwrap();
    assert!(!status.folded);
    assert!(status.reason.unwrap().contains("不支持"));
}
