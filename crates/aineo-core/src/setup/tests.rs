use super::*;

#[derive(Default, Debug, PartialEq)]
struct Fake {
    path: String,
    protocol: Option<Protocol>,
    shortcut: Option<String>,
    read_only: bool,
    locked: bool,
}
impl System for Fake {
    fn path(&self) -> Result<String> {
        Ok(self.path.clone())
    }
    fn set_path(&mut self, value: &str) -> Result<()> {
        self.path = value.into();
        Ok(())
    }
    fn protocol(&self) -> Result<Option<Protocol>> {
        Ok(self.protocol.clone())
    }
    fn set_protocol(&mut self, protocol: Option<&Protocol>) -> Result<()> {
        assert!(!self.read_only, "协议只读");
        self.protocol = protocol.cloned();
        Ok(())
    }
    fn shortcut(&self) -> Result<Option<String>> {
        Ok(self.shortcut.clone())
    }
    fn set_shortcut(&mut self, target: Option<&str>) -> Result<()> {
        if self.locked {
            return Err(invalid(Path::new("aineo.lnk"), "无法写入"));
        }
        self.shortcut = target.map(String::from);
        Ok(())
    }
}

#[test]
fn 安装写入入口() {
    // 场景：新装时添加用户 PATH、开始菜单和带引号的 aineo 链接命令
    let mut sys = Fake {
        path: r"C:\old".into(),
        ..Fake::default()
    };
    install_with(&mut sys, Path::new(r"D:\my hub")).unwrap();
    assert_eq!(sys.path, r"C:\old;D:\my hub");
    assert_eq!(
        sys.protocol.as_ref().unwrap().name.as_deref(),
        Some("URL:aineo")
    );
    assert_eq!(sys.protocol.as_ref().unwrap().marker.as_deref(), Some(""));
    assert_eq!(
        sys.shortcut.as_deref(),
        Some(r"D:\my hub\aineo-desktop.exe")
    );
    assert_eq!(
        sys.protocol.as_ref().unwrap().command.as_deref(),
        Some(r#""D:\my hub\aineo-desktop.exe" "%1""#)
    );
}

#[test]
fn 路径不重复添加() {
    // 场景：忽略大小写和末尾反斜杠，移除时保留相似目录与变量
    assert_eq!(add_path(r"C:\bin;D:\AINEO\", r"d:\aineo"), None);
    assert_eq!(add_path("", r"D:\aineo"), Some(r"D:\aineo".into()));
    assert_eq!(
        remove_path(r"%SDK%;D:\AINEO\;D:\aineo2", r"d:\aineo"),
        Some(r"%SDK%;D:\aineo2".into())
    );
    assert_eq!(remove_path(r"C:\bin", r"D:\aineo"), None);
}

#[test]
fn 链接指向自己() {
    // 场景：已指向自己可在只读时启动，指向其他位置则改写
    let mut sys = Fake {
        protocol: Some(Protocol::new(r#""D:\app.exe" "%1""#.into())),
        read_only: true,
        ..Fake::default()
    };
    ensure_with(&mut sys, Path::new(r"d:\app.exe")).unwrap();
    sys.read_only = false;
    ensure_with(&mut sys, Path::new(r"E:\app.exe")).unwrap();
    assert_eq!(
        sys.protocol.as_ref().unwrap().command.as_deref(),
        Some(r#""E:\app.exe" "%1""#)
    );
}

#[test]
fn 卸载清理入口() {
    // 场景：卸载旧副本保留新副本入口，卸载新副本后只剩原 PATH
    let mut sys = Fake {
        path: r"C:\bin".into(),
        ..Fake::default()
    };
    install_with(&mut sys, Path::new(r"D:\one")).unwrap();
    install_with(&mut sys, Path::new(r"D:\two")).unwrap();
    uninstall_with(&mut sys, Path::new(r"D:\one")).unwrap();
    assert_eq!(sys.path, r"C:\bin;D:\two");
    assert_eq!(sys.shortcut.as_deref(), Some(r"D:\two\aineo-desktop.exe"));
    assert_eq!(
        sys.protocol.as_ref().unwrap().command.as_deref(),
        Some(r#""D:\two\aineo-desktop.exe" "%1""#)
    );
    uninstall_with(&mut sys, Path::new(r"D:\two")).unwrap();
    assert_eq!(
        sys,
        Fake {
            path: r"C:\bin".into(),
            ..Fake::default()
        }
    );
}

#[test]
fn 快捷方式失败恢复已有入口() {
    // 场景：创建快捷方式失败，保留旧副本的协议和用户 PATH
    let mut sys = Fake {
        path: r"C:\bin".into(),
        protocol: Some(Protocol::new(r#""C:\old.exe" "%1""#.into())),
        locked: true,
        ..Fake::default()
    };
    assert!(install_with(&mut sys, Path::new(r"D:\one")).is_err());
    assert_eq!(sys.path, r"C:\bin");
    assert_eq!(
        sys.protocol.as_ref().unwrap().command.as_deref(),
        Some(r#""C:\old.exe" "%1""#)
    );
}

#[test]
fn 保留不完整的协议登记() {
    // 场景：旧登记没有打开命令，安装中途失败应原样保留协议名称和标记
    let old = Protocol {
        name: Some("旧名称".into()),
        marker: None,
        command: None,
    };
    let mut sys = Fake {
        protocol: Some(old.clone()),
        locked: true,
        ..Fake::default()
    };
    assert!(install_with(&mut sys, Path::new(r"D:\one")).is_err());
    assert_eq!(sys.protocol, Some(old));
}
