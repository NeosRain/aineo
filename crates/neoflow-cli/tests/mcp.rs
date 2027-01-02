use neoflow_core::{home::Home, launch};
use serde_json::{Value, json};
use std::{
    fs,
    io::{BufRead, BufReader, Write},
    process::{Child, ChildStdout, Command, Stdio},
    thread,
    time::{Duration, Instant},
};
use tempfile::TempDir;

struct Client {
    tmp: TempDir,
    child: Child,
    output: BufReader<ChildStdout>,
    next_id: u32,
}

impl Client {
    fn connect() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let mut child = Command::new(env!("CARGO_BIN_EXE_aineo"))
            .arg("mcp")
            .env_remove("NEOFLOW_HOME")
            .env("AINEO_HOME", tmp.path())
            .env("AINEO_SECRETS_FILE", tmp.path().join("fake.json"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let output = BufReader::new(child.stdout.take().unwrap());
        let mut client = Self {
            tmp,
            child,
            output,
            next_id: 1,
        };
        let info = client.request(
            "initialize",
            json!({
                "protocolVersion":"2025-06-18","capabilities":{},
                "clientInfo":{"name":"test-agent","version":"1"}
            }),
        );
        assert_eq!(info["serverInfo"]["name"], "aineo");
        assert!(有中文(&info["instructions"]));
        client.send(json!({"jsonrpc":"2.0","method":"notifications/initialized"}));
        client
    }

    fn send(&mut self, message: Value) {
        writeln!(self.child.stdin.as_mut().unwrap(), "{message}").unwrap();
    }

    fn request(&mut self, method: &str, params: Value) -> Value {
        let id = self.next_id;
        self.next_id += 1;
        self.send(json!({"jsonrpc":"2.0","id":id,"method":method,"params":params}));
        let mut line = String::new();
        assert_ne!(
            self.output.read_line(&mut line).unwrap(),
            0,
            "{method} 未收到响应"
        );
        let mut response: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(response["id"], id, "{response}");
        assert!(response.get("error").is_none(), "{response}");
        response["result"].take()
    }

    fn call(&mut self, name: &str, arguments: Value) -> Value {
        self.request("tools/call", json!({"name":name,"arguments":arguments}))
    }

    fn ok(&mut self, name: &str, arguments: Value) -> Value {
        let result = self.call(name, arguments);
        assert_ne!(result["isError"], true, "{result}");
        serde_json::from_str(result["content"][0]["text"].as_str().unwrap()).unwrap()
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        drop(self.child.stdin.take());
        let status = self.child.wait().unwrap();
        let home = Home::new(self.tmp.path());
        if home.apps_dir().join("demo/logs/run.json").exists()
            && let Err(error) = launch::stop(&home, "demo")
        {
            // 沙箱可能禁止 taskkill。测试程序会自行退出，等它释放临时目录。
            eprintln!("停止测试软件失败，等待自行退出：{error}");
            loop {
                match launch::try_status(&home, "demo") {
                    Ok(launch::RunState::Stopped) => break,
                    Ok(launch::RunState::Running { .. }) => {
                        thread::sleep(Duration::from_millis(100))
                    }
                    Err(error) => {
                        eprintln!("无法确认测试软件退出：{error}");
                        break;
                    }
                }
            }
        }
        if !thread::panicking() {
            assert!(status.success(), "{status}");
        }
    }
}

fn 有中文(value: &Value) -> bool {
    value
        .as_str()
        .unwrap()
        .chars()
        .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
}

#[test]
fn 列出全部工具() {
    // 场景：Agent 完成握手，列出全部工具，应有四十四个中文描述和对应的操作提示
    let mut client = Client::connect();
    let list = client.request("tools/list", json!({}));
    let tools = list["tools"].as_array().unwrap();
    assert_eq!(tools.len(), 44);
    for name in [
        "search_experience",
        "get_experience",
        "save_experience",
        "record_reuse",
        "list_projects",
        "borrow_device",
        "release_device",
        "check_updates",
        "list_profiles",
        "preview_profile",
        "apply_profile",
        "undo_profile",
        "search_catalog",
        "list_connections",
        "set_app_connection",
        "set_default_connection",
        "test_connection",
        "plan_migration",
        "migrate_app",
        "restore_migration",
        "list_categories",
        "set_category",
        "set_tags",
        "list_apps",
        "get_app",
        "launch_app",
        "stop_app",
        "read_logs",
        "register_app",
        "install_app",
        "update_app",
        "uninstall_app",
        "recent_activity",
        "get_settings",
        "set_setting",
        "read_config",
        "write_config",
        "list_backups",
        "restore_backup",
        "set_toggle",
        "run_action",
        "create_app",
        "get_tray_menu",
        "get_integration_guide",
    ] {
        let tool = tools.iter().find(|tool| tool["name"] == name).unwrap();
        assert!(有中文(&tool["description"]));
        assert_eq!(tool["inputSchema"]["type"], "object");
        assert_eq!(
            tool["annotations"]["readOnlyHint"] == true,
            matches!(
                name,
                "list_apps"
                    | "search_experience"
                    | "get_experience"
                    | "list_projects"
                    | "check_updates"
                    | "list_profiles"
                    | "preview_profile"
                    | "search_catalog"
                    | "list_connections"
                    | "test_connection"
                    | "plan_migration"
                    | "list_categories"
                    | "get_app"
                    | "read_logs"
                    | "recent_activity"
                    | "get_settings"
                    | "read_config"
                    | "list_backups"
                    | "get_tray_menu"
                    | "get_integration_guide"
            )
        );
        if name == "uninstall_app" {
            assert_eq!(tool["annotations"]["destructiveHint"], true);
        }
    }
}

#[test]
fn 两个项目通过代理共享经验并记录采用结果() {
    // 场景：一端提交草稿，另一端描述效果检索并采用，详情保留来源与结果
    let mut client = Client::connect();
    let home = Home::new(client.tmp.path());
    for name in ["来源", "新项目"] {
        let create =
            json!({"action":"create","name":name,"goal":"验证","steps":["验收"],"resources":[]});
        neoflow_core::projects::edit(&home, None, serde_json::from_value(create).unwrap()).unwrap();
    }
    let draft = json!({"project":"p1","title":"状态岛","summary":"持续任务收起，展开控制","keywords":"顶部胶囊 录音时长","history":"Claude · 试验一","tools":"Android"});
    let saved = client.ok("save_experience", draft.clone());
    let id = saved["id"].as_str().unwrap();
    assert_eq!(client.ok("save_experience", draft)["id"], id);
    let matches = client.ok("search_experience", json!({"query":"希望顶部胶囊能点开"}));
    assert_eq!(matches.as_array().unwrap().len(), 1);
    assert_eq!(matches[0]["id"], id);
    assert_eq!(matches[0]["summary"], "持续任务收起，展开控制");
    assert!(matches[0].get("history").is_none());
    let result = json!({"id":id,"project":"p2","adopted":true,"note":"平板通过"});
    client.ok("record_reuse", result.clone());
    client.ok("record_reuse", result);
    let detail = client.ok("get_experience", json!({"id":id}));
    assert_eq!(detail["history"], "Claude · 试验一");
    assert_eq!(detail["approved"], false);
    assert_eq!(detail["reuse"].as_array().unwrap().len(), 1);
    assert_eq!(detail["reuse"][0]["note"], "平板通过");
}

#[test]
fn 代理和看板共享设备票据() {
    // 场景：登记本机测试资源后，代理从 MCP 查询并借还，桌面同源数据跟着变化。
    let mut client = Client::connect();
    let home = Home::new(client.tmp.path());
    for change in [
        json!({"action":"resource","name":"平板","kind":"device","target":"Tablet"}),
        json!({"action":"create","name":"示例","goal":"验证","steps":["测试"],"resources":["r1"]}),
    ] {
        neoflow_core::projects::edit(&home, None, serde_json::from_value(change).unwrap()).unwrap();
    }
    assert_eq!(
        client.ok("list_projects", json!({}))["resources"][0]["target"],
        "Tablet"
    );
    let lease = client.ok(
        "borrow_device",
        json!({"project":"p2","resource":"r1","owner":"test"}),
    );
    assert_eq!(lease["position"], 0);
    client.ok(
        "release_device",
        json!({"ticket":lease["ticket"],"owner":"test"}),
    );
    assert!(
        neoflow_core::projects::load(&home)
            .unwrap()
            .queue
            .is_empty()
    );
}

#[test]
fn 读取托盘菜单() {
    // 场景：Agent 读取空根目录的托盘菜单，应返回空数组
    let mut client = Client::connect();
    assert_eq!(client.ok("get_tray_menu", json!({})), json!([]));
}

#[test]
fn 列出软件() {
    // 场景：有带标签的软件和坏清单，查询列表，应返回未运行的软件摘要并单列错误
    let mut client = Client::connect();
    let apps = client.tmp.path().join("apps");
    fs::create_dir_all(apps.join("web")).unwrap();
    fs::write(
        apps.join("web/aineo.toml"),
        r#"
id = "web"
name = "网页"
version = "1.0"
description = "示例"
tags = ["开发","网站"]
[run]
program = "npm"
cwd = "app"
[source]
kind = "copy"
"#,
    )
    .unwrap();
    fs::create_dir(apps.join("bad")).unwrap();
    fs::write(apps.join("bad/aineo.toml"), "[").unwrap();
    let list = client.ok("list_apps", json!({}));
    assert_eq!(
        list["apps"],
        json!([{"id":"web","name":"网页","version":"1.0",
        "description":"示例","tags":["开发","网站"],"source":"copy","cwd":"app","running":false,"external":false}])
    );
    assert_eq!(list["errors"][0]["folder"], "bad");
}

#[test]
fn 登记软件并留下动态() {
    // 场景：Agent 登记文件夹，再查列表和动态，应看到软件和带客户端名的成功记录
    let mut client = Client::connect();
    let src = client.tmp.path().join("demo");
    fs::create_dir(&src).unwrap();
    fs::write(src.join("demo.exe"), []).unwrap();
    client.ok("register_app", json!({"path":src}));
    assert_eq!(client.ok("list_apps", json!({}))["apps"][0]["id"], "demo");
    let records = client.ok("recent_activity", json!({}));
    assert_eq!(records.as_array().unwrap().len(), 1);
    assert_eq!(records[0]["actor"], "mcp:test-agent");
    assert_eq!(records[0]["app"], "demo");
    assert_eq!(records[0]["action"], "register_app");
    assert_eq!(records[0]["ok"], true);
    assert!(records[0]["time"].as_u64().unwrap() > 0);
    assert!(!records[0]["detail"].as_str().unwrap().is_empty());
}

#[test]
fn 软件还在运行时断开立即读到结束() {
    // 场景：Agent 启动软件后断开，立即读到输出结束，软件仍在运行（issue #015）
    let mut client = Client::connect();
    let src = client.tmp.path().join("demo");
    fs::create_dir(&src).unwrap();
    #[cfg(windows)]
    let entry = "powershell.exe -NoProfile -NonInteractive -Command 'Start-Sleep 20'";
    #[cfg(not(windows))]
    let entry = "sleep 20";
    client.ok("register_app", json!({"path":src,"entry":entry}));
    client.ok("launch_app", json!({"id":"demo"}));

    let start = Instant::now();
    drop(client.child.stdin.take());
    assert!(client.output.fill_buf().unwrap().is_empty());
    let elapsed = start.elapsed();
    assert!(
        elapsed < Duration::from_secs(8),
        "断开后等待输出结束耗时 {elapsed:?}"
    );
    let home = Home::new(client.tmp.path());
    assert!(launch::try_status(&home, "demo").unwrap().is_running());
}

#[test]
fn 启动读日志再停止() {
    // 场景：后台启动有输出的软件，读取日志再停止，详情应先运行后停止且保留输出
    let mut client = Client::connect();
    let src = client.tmp.path().join("demo");
    fs::create_dir(&src).unwrap();
    #[cfg(windows)]
    let entry =
        "powershell.exe -NoProfile -NonInteractive -Command 'Write-Output ready; Start-Sleep 15'";
    #[cfg(not(windows))]
    let entry = "sh -c 'echo ready; exec sleep 15'";
    client.ok("register_app", json!({"path":src,"entry":entry}));
    client.ok("launch_app", json!({"id":"demo"}));
    let start = Instant::now();
    loop {
        let lines = client.ok("read_logs", json!({"id":"demo","lines":1}));
        if lines == json!(["ready"]) {
            break;
        }
        assert!(start.elapsed() < Duration::from_secs(8), "{lines}");
        thread::sleep(Duration::from_millis(50));
    }
    let info = client.ok("get_app", json!({"id":"demo"}));
    assert_eq!(info["running"], true);
    assert_eq!(info["external"], false);
    assert_eq!(info["logs"], json!(["ready"]));
    assert_eq!(info["source"]["kind"], "local");
    client.ok("stop_app", json!({"id":"demo"}));
    assert_eq!(client.ok("get_app", json!({"id":"demo"}))["running"], false);
    let records = client.ok("recent_activity", json!({"limit":2}));
    assert_eq!(records.as_array().unwrap().len(), 2);
    assert_eq!(records[0]["action"], "stop_app");
    assert_eq!(records[1]["action"], "launch_app");
}

#[test]
fn 操作失败返回工具错误且服务不中断() {
    // 场景：启动不存在的软件，应返回中文工具错误，仍能查询失败动态
    let mut client = Client::connect();
    let result = client.call("launch_app", json!({"id":"absent"}));
    assert_eq!(result["isError"], true);
    assert_eq!(result["content"][0]["text"], "没有这个软件：absent");
    let records = client.ok("recent_activity", json!({}));
    assert_eq!(records[0]["ok"], false);
    assert_eq!(records[0]["app"], "absent");
    assert_eq!(records[0]["detail"], "没有这个软件：absent");
    assert_eq!(records[0]["error"], "没有这个软件：absent");
    assert_eq!(
        client.ok("recent_activity", json!({"source":"me"})),
        json!([])
    );
    assert_eq!(
        client.ok(
            "recent_activity",
            json!({"app":"absent","source":"agent","failed_only":true})
        ),
        records
    );
    assert_eq!(client.ok("list_apps", json!({}))["apps"], json!([]));
}

#[test]
fn 安装更新失败和卸载成功都留下动态() {
    // 场景：仓库名无效、本地软件不支持更新、卸载成功，三次操作均应记录结果
    let mut client = Client::connect();
    let src = client.tmp.path().join("demo");
    fs::create_dir(&src).unwrap();
    client.ok(
        "register_app",
        json!({"path":src, "id":"demo", "entry":"demo.exe", "copy":true}),
    );
    let install = client.call("install_app", json!({"repo":"invalid","id":"other"}));
    assert_eq!(install["isError"], true);
    assert!(
        install["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("GitHub 仓库格式")
    );
    let update = client.call("update_app", json!({"id":"demo"}));
    assert_eq!(update["isError"], true);
    assert!(
        update["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("拷贝登记")
    );
    client.ok("uninstall_app", json!({"id":"demo"}));
    assert_eq!(client.ok("list_apps", json!({}))["apps"], json!([]));
    let records = client.ok("recent_activity", json!({"limit":3}));
    assert_eq!(records[0]["action"], "uninstall_app");
    assert_eq!(records[0]["ok"], true);
    assert_eq!(records[1]["action"], "update_app");
    assert_eq!(records[1]["ok"], false);
    assert_eq!(records[2]["action"], "install_app");
    assert_eq!(records[2]["app"], "other");
    assert_eq!(records[2]["ok"], false);
}

#[test]
fn 日志按行数限制读取() {
    // 场景：日志超过两千行，详情、默认查询和超限查询应分别保留末尾 20、100、2000 行
    let mut client = Client::connect();
    let src = client.tmp.path().join("demo");
    fs::create_dir(&src).unwrap();
    client.ok("register_app", json!({"path":src, "entry":"demo.exe"}));
    let logs = client.tmp.path().join("apps/demo/logs");
    fs::create_dir(&logs).unwrap();
    fs::write(
        logs.join("latest.log"),
        format!("{}end\n", "line\n".repeat(2000)),
    )
    .unwrap();
    let info = client.ok("get_app", json!({"id":"demo"}));
    assert_eq!(info["logs"].as_array().unwrap().len(), 20);
    let lines = client.ok("read_logs", json!({"id":"demo"}));
    assert_eq!(lines.as_array().unwrap().len(), 100);
    let lines = client.ok("read_logs", json!({"id":"demo","lines":3000}));
    assert_eq!(lines.as_array().unwrap().len(), 2000);
    assert_eq!(lines[1999], "end");
}
mod common;
#[test]
fn 通过mcp查看设置并拨开关() {
    // 场景：Agent 查看设置、关闭再打开布尔开关，不操作系统自启和进程
    let mut c = Client::connect();
    c.ok("create_app", json!({"name":"sample"}));
    let dir = c.tmp.path().join("apps/sample");
    common::add_toggle(&dir);
    fs::write(dir.join("config/ui.json"), r#"{"enabled":true}"#).unwrap();
    assert_eq!(
        c.ok("get_settings", json!({"id":"sample"}))["toggles"][0]["state"],
        "on"
    );
    for (on, state) in [(false, "off"), (true, "on")] {
        assert_eq!(
            c.ok(
                "set_toggle",
                json!({"id":"sample","toggle":"switch","on":on})
            )["state"],
            state
        );
    }
}
#[test]
fn 通过mcp改设置并还原原文() {
    // 场景：Agent 修改配置后按名称还原备份，动态包含调用方且不记录配置原文
    let mut c = Client::connect();
    let guide = c.ok("get_integration_guide", json!({}));
    assert!(guide.as_str().unwrap().contains("[[config]]"));
    c.ok("create_app", json!({"name":"sample"}));
    common::add_toggle(&c.tmp.path().join("apps/sample"));
    let args = json!({"id":"sample","config":"ui"});
    c.ok(
        "write_config",
        json!({"id":"sample","config":"ui","text":"{\"enabled\":true}"}),
    );
    let changed = c.ok(
        "set_setting",
        json!({"id":"sample","setting":"enabled","value":false}),
    );
    assert_eq!(changed["needs_restart"], false);
    let copies = c.ok("list_backups", args.clone());
    assert_eq!(copies[0]["name"], changed["backup"]["name"]);
    c.ok(
        "restore_backup",
        json!({"id":"sample","config":"ui","backup":copies[0]["name"]}),
    );
    assert_eq!(c.ok("read_config", args), "{\"enabled\":true}");
    let records = c.ok("recent_activity", json!({}));
    assert_eq!(records.as_array().unwrap().len(), 4);
    assert_eq!(records[0]["actor"], "mcp:test-agent");
    assert_eq!(records[0]["action"], "restore_backup");
    assert_eq!(records[2]["detail"], "ui");
}

#[test]
fn 通过mcp编辑主分类与标签() {
    // 场景：Agent 读取名单后修改分类和标签，再通过详情确认并清空分类
    let mut c = Client::connect();
    let src = c.tmp.path().join("demo");
    fs::create_dir(&src).unwrap();
    fs::write(src.join("demo.exe"), []).unwrap();
    c.ok("register_app", json!({"path":src}));
    assert_eq!(c.ok("list_categories", json!({}))[0], "AI");
    c.ok("set_category", json!({"id":"demo","category":"AI"}));
    c.ok("set_tags", json!({"id":"demo","tags":["生成"]}));
    let m = c.ok("get_app", json!({"id":"demo"}));
    assert_eq!(m["category"], "AI");
    assert_eq!(m["tags"], json!(["生成"]));
    c.ok("set_category", json!({"id":"demo","category":null}));
    assert!(c.ok("get_app", json!({"id":"demo"}))["category"].is_null());
}

#[cfg(debug_assertions)]
#[test]
#[allow(non_snake_case)]
fn MCP列连接不含key() {
    // 场景：凭据存在时，MCP 只能看到是否已设置，不能读写 key
    let mut client = Client::connect();
    fs::write(
        client.tmp.path().join("connections.toml"),
        "[[connection]]\nid='relay'\nname='中转'\nkind='openai'\nbase_url='https://example.com/v1'",
    )
    .unwrap();
    fs::write(
        client.tmp.path().join("fake.json"),
        r#"{"relay":"fake-value"}"#,
    )
    .unwrap();
    client.ok("set_default_connection", json!({"id":"relay"}));
    let list = client.ok("list_connections", json!({}));
    assert_eq!(list[0]["id"], "relay");
    assert_eq!(list[0]["has_key"], true);
    assert_eq!(list[0]["is_default"], true);
    assert!(list[0].get("key").is_none() && !list.to_string().contains("fake-value"));
}

#[cfg(all(windows, debug_assertions))]
#[test]
fn 注入后子进程误打印凭据不进入日志() {
    // 场景：后台软件将注入的模拟值输出到标准输出和标准错误，日志和 MCP 均不能泄漏
    let mut client = Client::connect();
    let root = client.tmp.path().to_owned();
    let dir = root.join("apps/x");
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("aineo.toml"),
        r#"id="x"
name="测试"
[run]
program="cmd.exe"
args=["/d","/c","probe.cmd"]
cwd="."
[source]
kind="copy"
[api]
key_env="AINEO_TEST_INJECTED"
"#,
    )
    .unwrap();
    fs::write(dir.join("probe.cmd"), "@echo off\r\necho %AINEO_TEST_INJECTED%\r\necho %AINEO_TEST_INJECTED% 1>&2\r\nif defined AINEO_TEST_INJECTED echo ok>done\r\n").unwrap();
    fs::write(
        root.join("connections.toml"),
        "[[connection]]\nid='relay'\nname='中转'\nkind='openai'\nbase_url='https://example.com'",
    )
    .unwrap();
    fs::write(root.join("fake.json"), r#"{"relay":"fake-value"}"#).unwrap();
    client.ok("set_app_connection", json!({"app":"x","choice":"relay"}));
    client.ok("launch_app", json!({"id":"x"}));
    let start = Instant::now();
    while !dir.join("done").exists() || client.ok("get_app", json!({"id":"x"}))["running"] == true {
        assert!(start.elapsed() < Duration::from_secs(8));
        thread::sleep(Duration::from_millis(50));
    }
    let logs = client.ok("read_logs", json!({"id":"x"}));
    assert!(!logs.to_string().contains("fake-value"));
    assert!(
        !fs::read_to_string(dir.join("logs/latest.log"))
            .unwrap()
            .contains("fake-value")
    );
}

#[test]
fn 搜索软件目录() {
    // 场景：Agent 只读搜索缓存，标签忽略大小写并叠加主分类，目录里没有安装工具
    let mut client = Client::connect();
    let root = client.tmp.path();
    fs::write(
        root.join("settings.toml"),
        "catalog_url='https://127.0.0.1:1/'",
    )
    .unwrap();
    fs::create_dir(root.join("cache")).unwrap();
    let cache = json!({
        "version":1,"catalog_url":"https://127.0.0.1:1",
        "apps":[{"id":"demo","name":"样例","category":"AI","description":"绘图","tags":["Draw"],"repo":"org/tool",
        "manifest":"apps/demo/aineo.toml","manifest_sha256":"09ffc3831fa7d81837e3a2be4f30348738aeab6d53d936829bd14bb307885c50"}]
    });
    fs::write(root.join("cache/catalog.json"), cache.to_string()).unwrap();
    assert_eq!(
        client.ok("search_catalog", json!({"query":"draw","category":"AI"}))["apps"][0]["id"],
        "demo"
    );
    assert_eq!(
        client.ok("search_catalog", json!({"query":"draw","category":"开发"}))["apps"],
        json!([])
    );
    assert!(!client.tmp.path().join("apps").exists());
}

#[test]
fn 助手套用方案记来源() {
    // 场景：客户端套用配置型开关，动态只记一条，来源为握手时的客户端名
    let mut c = Client::connect();
    c.ok("create_app", json!({"name":"sample"}));
    let dir = c.tmp.path().join("apps/sample");
    common::add_toggle(&dir);
    fs::write(dir.join("config/ui.json"), r#"{"enabled":true}"#).unwrap();
    let args = json!({"id":"sample","profile_text":"version=1\napp='sample'\nname='关闭'\ndescription=''\n[toggles]\nswitch=false"});
    c.ok("apply_profile", args.clone());
    let records = c.ok("recent_activity", json!({}));
    assert_eq!(records[0]["action"], "apply_profile");
    assert_eq!(records[0]["actor"], "mcp:test-agent");
    assert_eq!(records[1]["action"], "create_app");
    assert_eq!(c.ok("preview_profile", args)[0]["status"], "same");
    c.ok("undo_profile", json!({"id":"sample"}));
    assert_eq!(
        c.ok("recent_activity", json!({}))[0]["action"],
        "undo_profile"
    );
}
