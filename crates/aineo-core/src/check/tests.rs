use super::*;
use crate::{
    fixtures::{self, BASE, BOOL, RAW},
    toggle::tests::Fake,
};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

fn demo(extra: &str) -> (tempfile::TempDir, Home, PathBuf) {
    let (tmp, home, dir) = fixtures::app(extra);
    fs::write(dir.join("app/demo.exe"), []).unwrap();
    (tmp, home, dir)
}

fn inspect(home: &Home) -> Report {
    app_with_host(home, &Fake::new(false, false), "demo").unwrap()
}

fn locations(report: &Report, level: Level) -> Vec<&str> {
    report
        .findings
        .iter()
        .filter(|f| f.level == level)
        .map(|f| f.at.as_str())
        .collect()
}

#[test]
fn 入口或工作目录不在了必须改() {
    // 场景：入口丢失或工作目录变成文件，指出路径，工作目录无效时不连报操作和开关，绝对路径的入口照样核对。
    let (tmp, h, dir) = fixtures::app("");
    let r = inspect(&h);
    assert!(!r.passed);
    assert_eq!(locations(&r, Level::Must), ["run.program"]);
    assert!(r.findings[0].problem.contains("demo.exe"));
    let text = BASE.replace("cwd=\"app\"", "cwd='lost'")
        + "
[[action]]
id='go'
label='执行'
program='gone.exe'
[[toggle]]
id='worker'
label='进程'
controls=['process']
process='gone.exe'";
    fs::write(dir.join("aineo.toml"), &text).unwrap();
    fs::write(dir.join("lost"), []).unwrap();
    let r = inspect(&h);
    assert_eq!(locations(&r, Level::Must), ["run.cwd"]);
    assert!(r.findings[0].problem.contains("lost"));
    let exe = tmp.path().join("python.exe");
    let text = text.replace("\"demo.exe\"", &format!("'{}'", exe.display()));
    fs::write(dir.join("aineo.toml"), text).unwrap();
    let r = inspect(&h);
    assert_eq!(locations(&r, Level::Must), ["run.cwd", "run.program"]);
    assert!(r.findings[1].problem.contains("python.exe"));
    fs::write(&exe, []).unwrap();
    assert_eq!(locations(&inspect(&h), Level::Must), ["run.cwd"]);
}

#[test]
fn 清单写坏时指出行号且不影响其他软件() {
    // 场景：坏清单和正常软件并存，单查和全查都指出错误行，其他软件仍有报告。
    let (_tmp, h, dir) = demo("");
    let broken = h.apps_dir().join("bad");
    fs::create_dir(&broken).unwrap();
    fs::write(broken.join("aineo.toml"), "id='bad'\nname='示例'\n[run]]\n").unwrap();
    let host = Fake::new(false, false);
    let reports = all_with_host(&h, &host).unwrap();
    assert_eq!(reports.len(), 2);
    assert_eq!(reports[0].id, "bad");
    assert!(!reports[0].passed);
    assert_eq!(locations(&reports[0], Level::Must), ["aineo.toml"]);
    let problem = &reports[0].findings[0].problem;
    assert!(
        !problem
            .split_once("清单格式错误：第 3 行，")
            .unwrap()
            .1
            .is_empty()
    );
    assert!(reports[1].passed);
    assert_eq!(reports[1].id, "demo");
    fs::write(dir.join("aineo.toml"), BASE.replace("demo\"", "other\"")).unwrap();
    assert!(inspect(&h).findings[0].problem.contains("ID"));
    fs::write(
        dir.join("aineo.toml"),
        BASE.replace("[run]", "[run]\nargs='PRIVATE_ARG'"),
    )
    .unwrap();
    let r = inspect(&h);
    assert!(!r.passed);
    assert!(r.findings[0].problem.contains("字段类型不符，应为 "));
    assert!(!serde_json::to_string(&r).unwrap().contains("PRIVATE_ARG"));
}

#[test]
fn 操作和开关缺少程序或计划任务() {
    // 场景：操作和开关的程序、计划任务不存在，指出具体位置，原因只留一行，任务关闭不算缺失。
    let (_tmp, h, _) = demo(
        "
[[action]]
id='clean'
label='清理'
program='{app}/clean.exe'
[[toggle]]
id='power'
label='运行'
controls=['process']
process='worker.exe'
[[toggle]]
id='boot'
label='自启'
controls=['autostart']
autostart={schtask='DemoTask'}
[[toggle]]
id='key'
label='注册表自启'
controls=['autostart']
autostart={run_key='DemoKey'}",
    );
    let mut host = Fake::new(false, false);
    host.missing_task = true;
    let r = app_with_host(&h, &host, "demo").unwrap();
    assert_eq!(
        locations(&r, Level::Must),
        ["action.clean", "toggle.power", "toggle.boot"]
    );
    for (finding, name) in r
        .findings
        .iter()
        .zip(["clean.exe", "worker.exe", "DemoTask"])
    {
        assert!(finding.problem.contains(name));
        assert!(!finding.problem.contains('\n'));
    }
    assert_eq!(
        locations(&inspect(&h), Level::Must),
        ["action.clean", "toggle.power"]
    );
}

#[test]
fn 配置文件格式坏了必须改() {
    // 场景：即使没有设置项，格式坏、非法路径和无法读成文本都要指出文件。
    let (_tmp, h, dir) = demo(&format!(
        "{RAW}
[[config]]
id='escape'
path='../external.ini'
[[config]]
id='invalid'
path='config/bad.toml'"
    ));
    fs::write(dir.join("config/data.json"), "{ PRIVATE_DATA").unwrap();
    fs::write(dir.join("config/bad.toml"), [255]).unwrap();
    let r = inspect(&h);
    assert_eq!(
        locations(&r, Level::Must),
        ["config.data", "config.escape", "config.invalid"]
    );
    assert!(r.findings[0].problem.contains("data.json"));
    assert!(r.findings[0].problem.contains("JSON"));
    assert!(!serde_json::to_string(&r).unwrap().contains("PRIVATE_DATA"));
}

fn setting(id: &str, file: &str, key: &str, label: &str, kind: &str) -> String {
    format!(
        "\n[[setting]]\nid='{id}'\nconfig='{file}'\nkey='{key}'\nlabel='{label}'\ntype='{kind}'\n"
    )
}

#[test]
fn 当前值与声明不符且不显示原值() {
    // 场景：类型、范围、选项不符和存在但无法解读的键均为必须改，输出不含原值。
    let extra = RAW.to_owned()
        + &setting("flag", "data", "flag", "可见", "bool")
        + &setting("count", "data", "count", "次数", "number")
        + "max=9\n"
        + &setting("mode", "data", "mode", "模式", "select")
        + "options=[{value='a',label='甲'}]\n"
        + "[[config]]\nid='ini'\npath='demo.ini'\n"
        + &setting("switch", "ini", "a.b", "开关", "bool")
        + "[[config]]\nid='toml'\npath='demo.toml'\n"
        + &setting("list", "toml", "a", "列表", "text")
        + &setting("limit", "toml", "n", "限额", "number")
        + "[[config]]\nid='yaml'\npath='demo.yaml'\n"
        + &setting("map", "yaml", "a", "映射", "text");
    let (_tmp, h, dir) = demo(&extra);
    fs::write(
        dir.join("config/data.json"),
        r#"{"flag":"PRIVATE","count":7654321,"mode":"PRIVATE"}"#,
    )
    .unwrap();
    fs::write(dir.join("demo.ini"), "[a]\nb=yes").unwrap();
    fs::write(dir.join("demo.toml"), "a=['PRIVATE']\nn=inf").unwrap();
    fs::write(dir.join("demo.yaml"), "a:\n  b: PRIVATE").unwrap();
    let r = inspect(&h);
    assert_eq!(
        locations(&r, Level::Must),
        [
            "setting.flag",
            "setting.count",
            "setting.mode",
            "setting.switch",
            "setting.list",
            "setting.limit",
            "setting.map"
        ]
    );
    for (f, label) in r
        .findings
        .iter()
        .zip(["可见", "次数", "模式", "开关", "列表", "限额", "映射"])
    {
        assert!(f.problem.contains(label));
    }
    let json = serde_json::to_string(&r).unwrap();
    for value in ["PRIVATE", "7654321", "yes"] {
        assert!(!json.contains(value));
    }
}

#[test]
fn 共用程序没写明脚本必须改() {
    // 场景：自带和外部解释器未写参数或只写选项都提醒，写明模块则通过（issue #016）
    let (tmp, h, dir) = demo("");
    let external = tmp.path().join("py.exe");
    let path = dir.join("aineo.toml");
    for exe in [dir.join("app/PythonW.exe"), external] {
        fs::write(&exe, []).unwrap();
        let text = BASE.replace("\"demo.exe\"", &format!("'{}'", exe.display()));
        fs::write(&path, text.replace("[run]", "[run]\nargs=['-m','tools.a']")).unwrap();
        assert!(inspect(&h).passed);
        for args in [
            "",
            "args=['-u','-m']",
            #[cfg(windows)]
            "args=['/quiet']",
        ] {
            fs::write(&path, text.replace("[run]", &format!("[run]\n{args}"))).unwrap();
            let r = inspect(&h);
            assert_eq!(locations(&r, Level::Must), ["run.args"]);
            let finding = &r.findings[0];
            assert!(finding.problem.contains("误停"));
            assert!(finding.fix.contains("脚本路径") && finding.fix.contains("-m"));
        }
    }
}

#[test]
fn 参数里的脚本文件不在必须改() {
    // 场景：入口和开关的脚本文件缺失时指出位置且不显示参数原文，沿用入口不重复报，补齐文件后通过（issue #016）
    let (_tmp, h, dir) = demo("");
    let cwd = dir.join("app");
    for name in ["PythonW.exe", "NODE.exe"] {
        fs::write(cwd.join(name), []).unwrap();
    }
    let text = BASE
        .replace("demo.exe", "PythonW.exe")
        .replace("[run]", "[run]\nargs=['-X','utf8','main.PY','later.py']")
        + "
[[toggle]]
id='default'
label='入口'
controls=['process']
process='PythonW.exe'
[[toggle]]
id='worker'
label='后台'
controls=['process']
process='NODE.exe'
process_args=['--log=private.js','{app}/worker.js']";
    let path = dir.join("aineo.toml");
    fs::write(&path, text).unwrap();
    let r = inspect(&h);
    assert_eq!(locations(&r, Level::Must), ["run.args", "toggle.worker"]);
    for finding in r.findings.iter().filter(|f| f.level == Level::Must) {
        assert!(finding.problem.contains("脚本文件不存在"));
    }
    let output = serde_json::to_string(&r).unwrap();
    for arg in ["utf8", "main.PY", "later.py", "private.js", "worker.js"] {
        assert!(!output.contains(arg));
    }
    fs::write(cwd.join("main.PY"), []).unwrap();
    assert_eq!(locations(&inspect(&h), Level::Must), ["toggle.worker"]);
    fs::write(cwd.join("worker.js"), []).unwrap();
    assert!(inspect(&h).passed);
}

#[test]
fn 超过八项设置没分组才提醒() {
    // 场景：九项未分组时提醒，给其中一项分组后只剩八项，不再提醒。
    let mut extra = RAW.to_owned();
    for i in 1..=9 {
        let id = format!("item-{i}");
        extra.push_str(&setting(&id, "data", &id, "项目", "text"));
    }
    let (_tmp, h, dir) = demo(&extra);
    assert!(locations(&inspect(&h), Level::Should).contains(&"setting"));
    fs::write(dir.join("aineo.toml"), format!("{BASE}{extra}group='常规'")).unwrap();
    assert!(!locations(&inspect(&h), Level::Should).contains(&"setting"));
}

#[test]
fn 有打开界面的操作却没写地址() {
    // 场景：操作名或本机网址提示补界面地址，参数里的凭据、路径和查询串不回显。
    let (_tmp, h, dir) = demo("[[action]]\nid='open'\nlabel='打开管理界面'");
    let r = inspect(&h);
    assert!(
        r.findings
            .iter()
            .any(|f| f.at == "ui" && f.fix.contains("[ui]"))
    );
    let path = dir.join("aineo.toml");
    for (prefix, url, origin) in [
        (
            "[run]",
            "http://PRIVATE:PRIVATE@localhost:8123/PRIVATE?key=PRIVATE",
            "http://localhost:8123",
        ),
        (
            "[[action]]\nid='web'\nlabel='管理'",
            "--url=https://[::1]:9443/PRIVATE",
            "https://[::1]:9443",
        ),
    ] {
        let args = format!("{prefix}\nargs=['{url}']");
        let text = if prefix == "[run]" {
            BASE.replace(prefix, &args)
        } else {
            BASE.to_owned() + &args
        };
        fs::write(&path, &text).unwrap();
        let r = inspect(&h);
        assert!(
            r.findings
                .iter()
                .any(|f| f.at == "ui" && f.fix.contains(origin))
        );
        assert!(!serde_json::to_string(&r).unwrap().contains("PRIVATE"));
        fs::write(&path, format!("{text}\n[ui]\nurl='http://localhost'")).unwrap();
        assert!(!locations(&inspect(&h), Level::Should).contains(&"ui"));
    }
}

#[test]
fn 成对按钮建议合成开关() {
    // 场景：只差一对反义词的操作提醒一次，不同对象不配对。
    let (_tmp, h, _) = demo(
        "
[[action]]
id='start'
label='全部开始'
[[action]]
id='pause'
label='全部暂停'
[[action]]
id='stop'
label='停止下载'",
    );
    let r = inspect(&h);
    let pairs: Vec<_> = r
        .findings
        .iter()
        .filter(|f| f.at.starts_with("action."))
        .collect();
    assert_eq!(pairs.len(), 1);
    assert_eq!(pairs[0].at, "action.start");
    assert!(pairs[0].fix.contains("开关"));
}

#[test]
fn 像凭据的设置提醒核对() {
    // 场景：文本的 ID、键或标签像凭据时提醒，数字上限和快捷键不提醒。
    let extra = RAW.to_owned()
        + &setting("api-key", "data", "a", "访问", "text")
        + &setting("auth", "data", "user.To_ken", "身份", "text")
        + &setting("login", "data", "b", "口 令", "text")
        + &setting("max-tokens", "data", "max_tokens", "上限", "number")
        + &setting("key", "data", "hotkey", "快捷键", "text");
    let (_tmp, h, _) = demo(&extra);
    let r = inspect(&h);
    assert!(r.passed);
    assert_eq!(
        locations(&r, Level::Should)
            .into_iter()
            .filter(|a| a.starts_with("setting."))
            .collect::<Vec<_>>(),
        ["setting.api-key", "setting.auth", "setting.login"]
    );
}

#[test]
fn 有默认值的设置不提醒缺失() {
    // 场景：文件未生成仍提醒，生成后只列出没默认值的缺项，补齐后不再提醒（issue #017）
    let extra = RAW.to_owned()
        + &setting("flag", "data", "flag", "可见", "bool")
        + "default=true\n"
        + &setting("name", "data", "name", "名称", "text");
    let (_tmp, h, dir) = demo(&extra);
    let path = dir.join("config/data.json");
    let problems = || {
        inspect(&h)
            .findings
            .into_iter()
            .filter(|f| f.at == "config.data")
            .map(|f| f.problem)
            .collect::<Vec<_>>()
    };
    assert!(problems()[0].contains("还没生成"));
    fs::write(&path, "{}").unwrap();
    assert_eq!(
        problems(),
        ["配置文件「config/data.json」中找不到设置项：名称"]
    );
    fs::write(&path, r#"{"name":"示例"}"#).unwrap();
    assert!(problems().is_empty());
    fs::write(&path, r#"{"name":"示例","flag":"wrong"}"#).unwrap();
    assert!(locations(&inspect(&h), Level::Must).contains(&"setting.flag"));
}

#[test]
fn 配置没生成或找不到设置项() {
    // 场景：缺文件或多个键时每个文件只报一条，列出缺项名称，忽略 null。
    let extra = RAW.to_owned()
        + &setting("a", "data", "a", "第一项", "text")
        + &setting("b", "data", "b", "第二项", "bool")
        + &setting("c", "data", "c", "空值", "number")
        + "[[config]]\nid='other'\npath='missing.ini'\n";
    let (_tmp, h, dir) = demo(&extra);
    fs::write(dir.join("config/data.json"), r#"{"c":null}"#).unwrap();
    let r = inspect(&h);
    assert!(r.passed);
    let files: Vec<_> = r
        .findings
        .iter()
        .filter(|f| f.at.starts_with("config."))
        .collect();
    assert_eq!(files.len(), 2);
    assert_eq!(files[0].at, "config.data");
    let problem = &files[0].problem;
    assert!(problem.contains("第一项") && problem.contains("第二项") && !problem.contains("空值"));
    assert!(files[1].problem.contains("missing.ini"));
}

#[test]
fn 没写简介或主分类() {
    // 场景：缺少简介和主分类时有两条建议，补齐后没有问题。
    let (_tmp, h, dir) = demo("");
    let r = inspect(&h);
    assert!(r.passed);
    assert_eq!(locations(&r, Level::Should), ["description", "category"]);
    fs::write(
        dir.join("aineo.toml"),
        format!("description='示例软件'\ncategory='开发'\n{BASE}"),
    )
    .unwrap();
    assert!(inspect(&h).findings.is_empty());
}

fn snapshot(dir: &Path) -> BTreeMap<PathBuf, Option<Vec<u8>>> {
    let mut files = BTreeMap::new();
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files.extend(snapshot(&path));
            files.insert(path, None);
        } else {
            files.insert(path.clone(), Some(fs::read(path).unwrap()));
        }
    }
    files
}

#[test]
fn 体检不改动任何文件() {
    // 场景：配置类型错误时单查和全查，软件文件夹的文件、子目录和内容保持不变。
    let (_tmp, h, dir) = demo(BOOL);
    fs::write(dir.join("config/data.json"), r#"{"visible":"wrong"}"#).unwrap();
    let before = snapshot(&dir);
    assert!(!inspect(&h).passed);
    let reports = all_with_host(&h, &Fake::new(false, false)).unwrap();
    assert_eq!(reports.len(), 1);
    assert!(!reports[0].passed);
    assert_eq!(snapshot(&dir), before);
}
