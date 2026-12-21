use super::*;
use crate::{home::Home, manifest::Source};
use std::{
    fs,
    path::{Path, PathBuf},
};
use tempfile::TempDir;

fn setup() -> (TempDir, Home, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let home = Home::new(tmp.path().join("root"));
    let src = tmp.path().join("My Tool_v2");
    fs::create_dir(&src).unwrap();
    fs::write(src.join("Tool.exe"), b"exe").unwrap();
    (tmp, home, src)
}

const VALID: &str = r#"
id = "demo"
name = "示例"
version = "2.1"
description = ""
[run]
program = "demo.exe"
args = []
cwd = "app"
[source]
kind = "copy"
"#;

fn manifest(home: &Home, folder: &str, content: &str) {
    let dir = home.apps_dir().join(folder);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("aineo.toml"), content).unwrap();
}

#[test]
fn 合法清单的软件被列出() {
    // 场景：多个软件各有合法清单时，按 ID 排序列出名字、版本和来源
    let (_tmp, home, _) = setup();
    manifest(&home, "demo", VALID);
    manifest(&home, "abc", &VALID.replace("demo", "abc"));
    let result = scan(&home);
    assert!(result.errors.is_empty());
    assert_eq!(result.apps.len(), 2);
    assert_eq!(result.apps[0].manifest.id, "abc");
    let m = &result.apps[1].manifest;
    assert_eq!(m.id, "demo");
    assert_eq!(m.name, "示例");
    assert_eq!(m.version, "2.1");
    assert_eq!(m.source, Source::Copy);
}

#[test]
fn 清单写错的软件单独报错不影响其他() {
    // 场景：格式错误、缺入口、空程序、非法或不一致的 ID 各自报错，正常软件仍列出
    let (_tmp, home, _) = setup();
    manifest(&home, "demo", VALID);
    manifest(&home, "bad", "[");
    manifest(
        &home,
        "missing",
        "id = 'missing'\nname = 'x'\n[source]\nkind = 'copy'",
    );
    manifest(
        &home,
        "empty",
        &VALID.replace("demo.exe", " ").replace("demo", "empty"),
    );
    manifest(&home, "bad_id", &VALID.replace("demo", "bad_id"));
    manifest(&home, "wrong", VALID);
    let result = scan(&home);
    assert_eq!(result.apps.len(), 1);
    assert_eq!(result.apps[0].manifest.id, "demo");
    assert_eq!(result.errors.len(), 5);
    for folder in ["bad", "missing", "empty", "bad_id", "wrong"] {
        assert!(
            result
                .errors
                .iter()
                .any(|e| e.folder == folder && !e.reason.is_empty())
        );
    }
}

#[test]
fn 没有清单的文件夹被忽略() {
    // 场景：首次使用或只有无清单文件夹时，列表和错误都为空
    let (_tmp, home, _) = setup();
    assert!(scan(&home).errors.is_empty());
    fs::create_dir_all(home.apps_dir().join("demo/config")).unwrap();
    let result = scan(&home);
    assert!(result.apps.is_empty() && result.errors.is_empty());
}

#[test]
fn 原地登记只写清单不动原文件夹() {
    // 场景：顶层只有一个 exe 时，默认登记指向原处，软件文件夹只有清单
    let (_tmp, home, src) = setup();
    register(&home, &src, RegisterOptions::default()).unwrap();
    let dir = home.apps_dir().join("my-tool-v2");
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
    assert!(dir.join("aineo.toml").is_file());
    let m = &scan(&home).apps[0].manifest;
    assert_eq!(m.name, "My Tool_v2");
    assert_eq!(m.run.program, "Tool.exe");
    assert!(m.run.args.is_empty());
    assert_eq!(m.run.cwd, dunce::canonicalize(&src).unwrap());
    assert_eq!(
        m.source,
        Source::Local {
            path: dunce::canonicalize(&src).unwrap()
        }
    );
    assert_eq!(fs::read_dir(&src).unwrap().count(), 1);
    assert_eq!(fs::read(src.join("Tool.exe")).unwrap(), b"exe");
}

#[test]
fn 多个exe且没指定入口时不登记() {
    // 场景：顶层存在多个 exe 时，提示指定入口并且不留下软件文件夹
    let (_tmp, home, src) = setup();
    fs::write(src.join("Other.EXE"), "").unwrap();
    let err = register(&home, &src, RegisterOptions::default()).unwrap_err();
    assert!(err.to_string().contains("--entry"));
    assert!(!home.apps_dir().join("my-tool-v2").exists());
}

#[test]
fn 原文件夹正是apps时拒绝写回() {
    // 场景：把 apps 自身当作原文件夹登记时，不应向原处添加清单
    let (_tmp, home, _) = setup();
    let src = home.apps_dir();
    fs::create_dir_all(&src).unwrap();
    fs::write(src.join("demo.exe"), "").unwrap();
    assert!(register(&home, &src, RegisterOptions::default()).is_err());
    assert_eq!(fs::read_dir(&src).unwrap().count(), 1);
}

#[test]
fn 入口保留反斜杠() {
    // 场景：登记相对路径或带空格的绝对路径，保留反斜杠并分离参数（issue #010）
    for (entry, program, args) in [
        (r"bin\snow_shot.exe", r"bin\snow_shot.exe", vec![]),
        (
            r#""C:\Program Files\x\a.exe" --flag"#,
            r"C:\Program Files\x\a.exe",
            vec!["--flag"],
        ),
        (r"bin\O'Brien.exe 'a b'", r"bin\O'Brien.exe", vec!["a b"]),
        (
            r#""bin\O'Brien.exe" "a b""#,
            r"bin\O'Brien.exe",
            vec!["a b"],
        ),
    ] {
        let (_tmp, home, src) = setup();
        let options = RegisterOptions {
            entry: Some(entry.into()),
            ..Default::default()
        };
        let run = register(&home, &src, options).unwrap().manifest.run;
        assert_eq!(run.program, program);
        assert_eq!(run.args, args);
    }
}

#[test]
fn 空程序和引号不完整的入口不能登记() {
    // 场景：显式入口无效时，提示修正命令且不回退到自动发现
    let (_tmp, home, src) = setup();
    for entry in ["  ", "'' arg", "python 'unfinished"] {
        let options = RegisterOptions {
            entry: Some(entry.into()),
            ..Default::default()
        };
        let err = register(&home, &src, options).unwrap_err();
        assert!(err.to_string().contains("--entry"));
        assert!(!home.apps_dir().join("my-tool-v2").exists());
    }
}

#[test]
fn 拷贝登记没有配置时卸载不留空目录() {
    // 场景：拷贝登记尚未产生配置时，普通卸载删除整个软件文件夹
    let (_tmp, home, src) = setup();
    register(&home, &src, copy_options()).unwrap();
    uninstall(&home, "my-tool-v2", false).unwrap();
    assert!(!home.apps_dir().join("my-tool-v2").exists());
}

fn link_dir(target: &Path, link: PathBuf) {
    #[cfg(unix)]
    std::os::unix::fs::symlink(target, link).unwrap();
    #[cfg(windows)]
    {
        // 普通用户可以建立目录联接，不要求开启开发者模式。
        let output = std::process::Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command",
                "New-Item -ItemType Junction -Path $env:TEST_LINK -Target $env:TEST_TARGET -ErrorAction Stop"])
            .env("TEST_LINK", link)
            .env("TEST_TARGET", target)
            .output().unwrap();
        assert!(output.status.success(), "{output:?}");
    }
}

#[test]
fn 外部链接不能用于拷贝或卸载() {
    // 场景：来源或软件文件夹内有越界链接时，拒绝拷贝和卸载，保护外部文件
    let (tmp, home, src) = setup();
    let outside = tmp.path().join("outside");
    fs::create_dir(&outside).unwrap();
    fs::write(outside.join("data"), "keep").unwrap();
    link_dir(&outside, src.join("link"));
    assert!(register(&home, &src, copy_options()).is_err());
    assert!(!home.apps_dir().join("my-tool-v2").exists());
    manifest(&home, "demo", VALID);
    link_dir(&outside, home.apps_dir().join("demo/app"));
    assert!(uninstall(&home, "demo", true).is_err());
    assert!(home.apps_dir().join("demo/aineo.toml").is_file());
    assert_eq!(fs::read(outside.join("data")).unwrap(), b"keep");
}

#[test]
fn 管理目录链接到外部时不读写外部软件() {
    // 场景：apps 指向外部时，扫描报告错误，登记和卸载不得改动链接目标
    let (tmp, home, src) = setup();
    let other = Home::new(tmp.path().join("other"));
    manifest(&other, "demo", VALID);
    fs::create_dir(&home.root).unwrap();
    link_dir(&other.apps_dir(), home.apps_dir());
    let result = scan(&home);
    assert!(result.apps.is_empty());
    assert_eq!(result.errors.len(), 1);
    assert!(register(&home, &src, RegisterOptions::default()).is_err());
    assert!(uninstall(&home, "demo", true).is_err());
    assert!(other.apps_dir().join("demo/aineo.toml").is_file());
    assert!(!other.apps_dir().join("my-tool-v2").exists());
}

#[test]
fn 子文件夹里的exe不作为入口() {
    // 场景：只有子文件夹中存在 exe 时，拒绝自动登记并提示指定入口
    let (tmp, home, _) = setup();
    let err = register(&home, tmp.path(), RegisterOptions::default()).unwrap_err();
    assert!(err.to_string().contains("--entry"));
}

fn copy_options() -> RegisterOptions {
    RegisterOptions {
        copy: true,
        ..Default::default()
    }
}

#[test]
fn 加copy时本体复制进app目录() {
    // 场景：拷贝登记时，顶层和子文件夹一起复制，入口相对软件文件夹
    let (_tmp, home, src) = setup();
    fs::create_dir(src.join("nested")).unwrap();
    fs::write(src.join("nested/data"), b"data").unwrap();
    register(&home, &src, copy_options()).unwrap();
    let m = &scan(&home).apps[0].manifest;
    assert_eq!(m.source, Source::Copy);
    assert_eq!(m.run.cwd, Path::new("app"));
    let app = home.apps_dir().join("my-tool-v2/app");
    assert_eq!(fs::read(app.join("Tool.exe")).unwrap(), b"exe");
    assert_eq!(fs::read(app.join("nested/data")).unwrap(), b"data");
    assert!(src.join("Tool.exe").is_file());
}

#[test]
fn 已占用的id优先提示更换且不覆盖配置() {
    // 场景：同名软件文件夹只剩配置且新来源没有 exe 时，优先提示换 ID 并保护配置
    let (_tmp, home, src) = setup();
    let dir = home.apps_dir().join("my-tool-v2/config");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("settings"), "keep").unwrap();
    fs::remove_file(src.join("Tool.exe")).unwrap();
    let error = register(&home, &src, copy_options()).unwrap_err();
    assert!(error.to_string().contains("--id"));
    assert_eq!(fs::read(dir.join("settings")).unwrap(), b"keep");
}

#[test]
fn id重名时拒绝登记() {
    // 场景：默认 ID 已被占用时，提示改用 --id 并保留已有清单
    let (_tmp, home, src) = setup();
    register(&home, &src, RegisterOptions::default()).unwrap();
    let err = register(&home, &src, copy_options()).unwrap_err();
    assert!(err.to_string().contains("--id"));
    assert!(matches!(
        scan(&home).apps[0].manifest.source,
        Source::Local { .. }
    ));
}

#[test]
fn 卸载原地登记的软件不碰原文件夹() {
    // 场景：原地登记后有日志时，卸载只移除软件文件夹，保留原文件夹
    let (_tmp, home, src) = setup();
    register(&home, &src, RegisterOptions::default()).unwrap();
    let dir = home.apps_dir().join("my-tool-v2");
    fs::create_dir(dir.join("logs")).unwrap();
    uninstall(&home, "my-tool-v2", false).unwrap();
    assert!(!dir.exists());
    assert_eq!(fs::read(src.join("Tool.exe")).unwrap(), b"exe");
}

#[test]
fn 卸载拷贝登记的软件保留配置_加purge全删() {
    // 场景：拷贝登记后普通卸载只留配置，彻底卸载连配置一起删除
    for purge in [false, true] {
        let (_tmp, home, src) = setup();
        register(&home, &src, copy_options()).unwrap();
        let dir = home.apps_dir().join("my-tool-v2");
        fs::create_dir(dir.join("config")).unwrap();
        fs::write(dir.join("config/settings"), "keep").unwrap();
        fs::create_dir(dir.join("logs")).unwrap();
        uninstall(&home, "my-tool-v2", purge).unwrap();
        if purge {
            assert!(!dir.exists());
        } else {
            assert_eq!(fs::read(dir.join("config/settings")).unwrap(), b"keep");
            assert_eq!(fs::read_dir(dir).unwrap().count(), 1);
            assert!(scan(&home).apps.is_empty());
        }
    }
}

#[test]
fn 指定入口命令被拆成程序和参数() {
    // 场景：指定 Python 命令和自定义 ID 时，清单分别记录程序和参数
    let (_tmp, home, src) = setup();
    let options = RegisterOptions {
        id: Some("custom".into()),
        entry: Some("python admask.py".into()),
        copy: false,
    };
    register(&home, &src, options).unwrap();
    let m = &scan(&home).apps[0].manifest;
    assert_eq!(m.id, "custom");
    assert_eq!(m.run.program, "python");
    assert_eq!(m.run.args, ["admask.py"]);
}

#[test]
fn 越界的id和不匹配的清单不能用于删除() {
    // 场景：ID 包含父目录或清单不属于该软件时，拒绝登记或删除
    let (_tmp, home, src) = setup();
    let options = RegisterOptions {
        id: Some("../demo".into()),
        ..Default::default()
    };
    assert!(register(&home, &src, options).is_err());
    manifest(&home, "wrong", VALID);
    manifest(&home, "../demo", VALID);
    assert!(uninstall(&home, "../demo", true).is_err());
    assert!(uninstall(&home, "wrong", true).is_err());
    assert!(home.apps_dir().join("../demo/aineo.toml").is_file());
    assert!(home.apps_dir().join("wrong/aineo.toml").is_file());
}

#[test]
fn 拷贝不能把目标递归复制进自身() {
    // 场景：根目录在来源内时，拷贝登记被拒绝且不留下本体
    let (_tmp, _, src) = setup();
    let home = Home::new(src.join("root"));
    assert!(register(&home, &src, copy_options()).is_err());
    assert!(!home.apps_dir().join("my-tool-v2").exists());
}

#[test]
fn 构建输出文件夹取exe名作名字() {
    // 场景：dist 只有 HotkeyHint.exe 时，登记取程序名并生成小写 ID（issue #001）
    let (_tmp, home, src) = setup();
    let dist = src.join("dist");
    fs::create_dir(&dist).unwrap();
    fs::write(dist.join("HotkeyHint.exe"), b"exe").unwrap();
    register(&home, &dist, RegisterOptions::default()).unwrap();
    let m = &scan(&home).apps[0].manifest;
    assert_eq!(m.id, "hotkeyhint");
    assert_eq!(m.name, "HotkeyHint");
    assert_eq!(m.run.program, "HotkeyHint.exe");
}

#[test]
fn 构建输出文件夹加入口时取上级文件夹名() {
    // 场景：指定入口时，跳过连续的构建输出目录，取最近的普通文件夹名
    let (_tmp, home, src) = setup();
    let dir = src.join("xxx/Bin/RELEASE");
    fs::create_dir_all(&dir).unwrap();
    let options = RegisterOptions {
        entry: Some("python main.py".into()),
        ..Default::default()
    };
    let m = register(&home, &dir, options).unwrap().manifest;
    assert_eq!(m.name, "xxx");
    assert_eq!(m.id, "xxx");
}

#[test]
fn 普通文件夹名不受影响() {
    // 场景：普通文件夹只有一个 exe 时，仍保留文件夹原名
    let (_tmp, home, src) = setup();
    let m = register(&home, &src, RegisterOptions::default())
        .unwrap()
        .manifest;
    assert_eq!(m.name, "My Tool_v2");
    assert_eq!(m.id, "my-tool-v2");
}

#[test]
fn 中文文件夹名生成拼音id() {
    // 场景：登记中文文件夹时，名字保留中文，ID 使用无声调拼音
    let (_tmp, home, src) = setup();
    let dir = src.join("语音合成");
    fs::create_dir(&dir).unwrap();
    fs::write(dir.join("Tool.exe"), b"exe").unwrap();
    let m = register(&home, &dir, RegisterOptions::default())
        .unwrap()
        .manifest;
    assert_eq!(m.id, "yuyinhecheng");
    assert_eq!(m.name, "语音合成");
}

#[test]
fn 无法生成id时提示指定() {
    // 场景：全符号名字无法生成 ID 时，提示 --id，指定后保留原名
    let (_tmp, home, src) = setup();
    let dir = src.join("!!!");
    fs::create_dir(&dir).unwrap();
    fs::write(dir.join("Tool.exe"), b"exe").unwrap();
    let error = register(&home, &dir, RegisterOptions::default()).unwrap_err();
    assert!(error.to_string().contains("--id"));
    let options = RegisterOptions {
        id: Some("custom".into()),
        ..Default::default()
    };
    let m = register(&home, &dir, options).unwrap().manifest;
    assert_eq!(m.id, "custom");
    assert_eq!(m.name, "!!!");
}

#[test]
fn 构建输出文件夹显式id已占用时优先提示更换() {
    // 场景：构建输出目录没有 exe 且指定 ID 已占用时，仍优先提示换 ID
    let (_tmp, home, src) = setup();
    manifest(&home, "demo", VALID);
    let dir = src.join("dist");
    fs::create_dir(&dir).unwrap();
    let options = RegisterOptions {
        id: Some("demo".into()),
        ..Default::default()
    };
    let error = register(&home, &dir, options).unwrap_err();
    assert!(error.to_string().contains("--id"));
}

#[cfg(windows)]
#[test]
fn 清单路径不带扩展前缀() {
    // 场景：原地登记普通路径后，清单的来源和工作目录都不带扩展前缀（issue #002）
    let (_tmp, home, src) = setup();
    register(&home, &src, RegisterOptions::default()).unwrap();
    let m = info(&home, "my-tool-v2").unwrap().manifest;
    let Source::Local { path } = m.source else {
        panic!("应为原地登记")
    };
    assert!(!path.to_string_lossy().starts_with(r"\\?\"));
    assert!(!m.run.cwd.to_string_lossy().starts_with(r"\\?\"));
}

#[cfg(windows)]
#[test]
fn 软件文件夹路径不带扩展前缀() {
    // 场景：登记后查询软件，返回普通形式的软件文件夹路径
    let (_tmp, home, src) = setup();
    register(&home, &src, RegisterOptions::default()).unwrap();
    assert!(
        !info(&home, "my-tool-v2")
            .unwrap()
            .dir
            .to_string_lossy()
            .starts_with(r"\\?\")
    );
}

#[cfg(windows)]
#[test]
fn 旧清单带扩展前缀仍可用() {
    // 场景：旧清单的来源和工作目录带扩展前缀，仍能扫描、查询并前台启动
    use crate::launch::{Launched, Mode, launch};
    let (_tmp, home, src) = setup();
    let path = PathBuf::from(format!(
        r"\\?\{}",
        dunce::canonicalize(&src).unwrap().display()
    ));
    let mut m: Manifest = toml::from_str(VALID).unwrap();
    m.source = Source::Local { path: path.clone() };
    m.run.cwd = path.clone();
    m.run.program = "cmd.exe".into();
    m.run.args = vec!["/d".into(), "/c".into(), "exit 7".into()];
    manifest(&home, "demo", &toml::to_string(&m).unwrap());
    assert_eq!(scan(&home).apps[0].manifest.source, Source::Local { path });
    assert_eq!(info(&home, "demo").unwrap().manifest.id, "demo");
    assert!(matches!(
        launch(&home, "demo", Mode::Wait).unwrap(),
        Launched::Exited { code: 7 }
    ));
}

#[cfg(windows)]
#[test]
fn 根目录超长仍不能在来源内登记() {
    // 场景：根目录因超长保留扩展前缀而来源没有，登记仍应在创建 apps 前被拒绝（issue #002）
    let (_tmp, _, src) = setup();
    let root = src.join("a".repeat(150)).join("b".repeat(150));
    fs::create_dir_all(&root).unwrap();
    let home = Home::new(root);
    let error = register(&home, &src, RegisterOptions::default()).unwrap_err();
    assert!(error.to_string().contains("根目录不能位于原文件夹"));
    assert!(!home.apps_dir().exists());
}

#[test]
fn 改分类保留清单其余内容() {
    // 场景：更换主分类，保留行内注释、标签和其余段
    let (_tmp, h, _) = setup();
    let raw = format!("# 保留\ncategory  =  \"AI\" # 注释\ntags=['x']\n{VALID}");
    manifest(&h, "demo", &raw);
    set_category(&h, "demo", Some("开发".into())).unwrap();
    assert_eq!(
        fs::read_to_string(h.apps_dir().join("demo/aineo.toml")).unwrap(),
        raw.replace("AI", "开发")
    );
}
#[test]
fn 分类必须在名单里() {
    // 场景：软件设置名单之外的主分类，拒绝修改
    let (_tmp, h, _) = setup();
    manifest(&h, "demo", VALID);
    assert!(set_category(&h, "demo", Some("未知".into())).is_err());
}

#[test]
fn 清空分类保留前置注释与换行() {
    // 场景：清空分类时保留独立注释和其他行的换行格式
    let (_tmp, h, _) = setup();
    let raw = format!("# 备注\r\ncategory = '开发'\r\n{VALID}");
    manifest(&h, "demo", &raw);
    set_category(&h, "demo", None).unwrap();
    assert_eq!(
        fs::read_to_string(h.apps_dir().join("demo/aineo.toml")).unwrap(),
        format!("# 备注\r\n{VALID}")
    );
}
