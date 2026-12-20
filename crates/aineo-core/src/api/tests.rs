use super::*;
use crate::fixtures::{BASE, app};
use std::{cell::RefCell, collections::HashMap, fs};

#[derive(Default)]
struct Fake(RefCell<HashMap<String, String>>);
impl Secrets for Fake {
    fn get(&self, id: &str) -> Result<Option<String>, String> {
        Ok(self.0.borrow().get(id).cloned())
    }
    fn set(&self, id: &str, key: &str) -> Result<(), String> {
        self.0.borrow_mut().insert(id.into(), key.into());
        Ok(())
    }
    fn delete(&self, id: &str) -> Result<(), String> {
        self.0.borrow_mut().remove(id);
        Ok(())
    }
}

fn conn(id: &str) -> Connection {
    Connection {
        id: id.into(),
        name: "中转".into(),
        kind: Kind::Openai,
        base_url: "https://example.com/v1".into(),
        model: Some("chat".into()),
    }
}
fn setup(extra: &str) -> (tempfile::TempDir, Home, Fake) {
    let (tmp, h, _) = app(extra);
    let s = Fake::default();
    for id in ["a", "b"] {
        add(&h, conn(id)).unwrap();
        set_key(&h, &s, id, "fake-value").unwrap();
    }
    set_default(&h, "a").unwrap();
    (tmp, h, s)
}

#[test]
fn 添加连接与存key不落盘() {
    // 场景：添加后尚未设置 key，存入后只改变 has_key，文件保留注释
    let (_tmp, h, _) = app("");
    let path = h.root.join("connections.toml");
    fs::write(&path, "# 我的连接\n").unwrap();
    let s = Fake::default();
    add(&h, conn("relay")).unwrap();
    assert!(!list(&h, &s).unwrap()[0].has_key);
    set_key(&h, &s, "relay", "fake-value").unwrap();
    assert!(list(&h, &s).unwrap()[0].has_key);
    let text = fs::read_to_string(path).unwrap();
    assert!(text.contains("# 我的连接") && !text.contains("fake-value") && !text.contains("key"));
}

#[test]
fn 默认与单独指定() {
    // 场景：默认 a，x 指定 b，y 禁用，z 跟随默认
    let (_tmp, h, s) = setup("");
    for id in ["x", "y", "z"] {
        let dir = h.apps_dir().join(id);
        fs::create_dir(&dir).unwrap();
        fs::write(
            dir.join("aineo.toml"),
            format!("{}[api]", BASE.replace("demo", id)),
        )
        .unwrap();
    }
    set_app(&h, "x", Choice::Conn("b")).unwrap();
    set_app(&h, "y", Choice::None).unwrap();
    assert_eq!(resolve(&h, &s, "x").unwrap().unwrap().conn.id, "b");
    assert!(resolve(&h, &s, "y").unwrap().is_none());
    assert_eq!(resolve(&h, &s, "z").unwrap().unwrap().conn.id, "a");
    set_app(&h, "x", Choice::Default).unwrap();
    assert_eq!(resolve(&h, &s, "x").unwrap().unwrap().conn.id, "a");
}

#[test]
fn 环境变量名可自定义() {
    // 场景：默认变量与改名后的变量，都携带当前连接的地址、key 和模型
    let (_tmp, h, s) = setup("[api]");
    assert_eq!(
        env_for(&h, &s, "demo").unwrap(),
        [
            ("AINEO_API_BASE".into(), "https://example.com/v1".into()),
            ("AINEO_API_KEY".into(), "fake-value".into()),
            ("AINEO_API_MODEL".into(), "chat".into())
        ]
    );
    let (_tmp, h, s) = setup("[api]\nkey_env='OPENAI_API_KEY'\nbase_env='URL'\nmodel_env='MODEL'");
    assert_eq!(
        env_for(&h, &s, "demo").unwrap(),
        [
            ("URL".into(), "https://example.com/v1".into()),
            ("OPENAI_API_KEY".into(), "fake-value".into()),
            ("MODEL".into(), "chat".into())
        ]
    );
}

#[test]
fn 删除连接清理引用() {
    // 场景：删除指定连接后跟随默认，删默认后不再注入，凭据同时清除
    let (_tmp, h, s) = setup("[api]");
    set_app(&h, "demo", Choice::Conn("b")).unwrap();
    remove(&h, &s, "b").unwrap();
    assert!(s.get("b").unwrap().is_none());
    assert_eq!(resolve(&h, &s, "demo").unwrap().unwrap().conn.id, "a");
    remove(&h, &s, "a").unwrap();
    assert!(resolve(&h, &s, "demo").unwrap().is_none());
    assert!(
        !fs::read_to_string(h.root.join("connections.toml"))
            .unwrap()
            .contains("default")
    );
}

#[test]
fn 类型不符被拒绝() {
    // 场景：清单只接受 anthropic，禁止显式指定 openai，默认不匹配时也不注入
    let (_tmp, h, s) = setup("[api]\nkinds=['anthropic']");
    assert!(set_app(&h, "demo", Choice::Conn("b")).is_err());
    assert!(env_for(&h, &s, "demo").unwrap().is_empty());
}

#[test]
fn 检测连接() {
    // 场景：本地服务按类型校验认证头，200 通，401 只报告状态码
    let (_tmp, h, s) = setup("");
    for (kind, status, expected) in [
        (Kind::Openai, 200, "通"),
        (Kind::Anthropic, 401, "HTTP 401"),
    ] {
        let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
        let mut c = conn("a");
        c.kind = kind;
        c.base_url = format!("http://{}/v1/", server.server_addr());
        update(&h, c).unwrap();
        let worker = std::thread::spawn(move || {
            let req = server
                .recv_timeout(std::time::Duration::from_secs(5))
                .unwrap()
                .unwrap();
            assert_eq!(req.url(), "/v1/models");
            assert_eq!(req.method(), &tiny_http::Method::Get);
            let header = |name: &'static str| {
                req.headers()
                    .iter()
                    .find(|v| v.field.equiv(name))
                    .map(|v| v.value.as_str())
            };
            match kind {
                Kind::Openai => {
                    assert_eq!(header("Authorization"), Some("Bearer fake-value"));
                    assert_eq!(header("x-api-key"), None);
                }
                _ => {
                    assert_eq!(header("x-api-key"), Some("fake-value"));
                    assert_eq!(header("anthropic-version"), Some("2023-06-01"));
                    assert_eq!(header("Authorization"), None);
                }
            }
            req.respond(tiny_http::Response::from_string("fake-value").with_status_code(status))
                .unwrap();
        });
        let result = test(&h, &s, "a").unwrap();
        worker.join().unwrap();
        assert_eq!(result, expected);
    }
}

#[test]
fn 无声明或无key不注入() {
    // 场景：未声明、无默认或未设 key 时不注入，也不报错
    let (_tmp, h, s) = setup("");
    assert!(env_for(&h, &s, "demo").unwrap().is_empty());
    let (_tmp, h, _) = app("[api]");
    let s = Fake::default();
    assert!(env_for(&h, &s, "demo").unwrap().is_empty());
    add(&h, conn("a")).unwrap();
    set_default(&h, "a").unwrap();
    assert!(env_for(&h, &s, "demo").unwrap().is_empty());
}

#[test]
fn 拒绝无效连接且编辑保留注释() {
    // 场景：无效或重复连接不能写入，合法编辑保留注释和未知字段
    let (_tmp, h, _) = app("");
    assert!(add(&h, conn("../bad")).is_err());
    let mut c = conn("a");
    c.base_url = "file:///bad".into();
    assert!(add(&h, c).is_err());
    let path = h.root.join("connections.toml");
    fs::write(&path,"[[connection]]\nid='a'\nname='旧' # 保留\nkind='openai'\nbase_url='https://example.com'\nextra=1\n").unwrap();
    assert!(add(&h, conn("a")).is_err());
    update(&h, conn("a")).unwrap();
    let text = fs::read_to_string(path).unwrap();
    assert!(text.contains("# 保留") && text.contains("extra=1") && text.contains("中转"));
}

#[test]
fn 下拉框仅需元数据且遵循清单() {
    // 场景：详情选项不需要访问凭据，只有声明了 API 的软件才有选择
    let (_tmp, h, _) = setup("");
    assert!(app_options(&h, "demo").unwrap().is_none());
    let (_tmp, h, _) = setup("[api]\nkinds=['openai']");
    set_app(&h, "demo", Choice::None).unwrap();
    let options = serde_json::to_value(app_options(&h, "demo").unwrap()).unwrap();
    assert_eq!(options["choice"], "none");
    assert_eq!(options["kinds"][0], "openai");
    assert_eq!(
        options["connections"][0],
        serde_json::json!({"id":"a","name":"中转","kind":"openai","is_default":true})
    );
}

#[test]
fn 检测不跟随跳转且不回显网络错误细节() {
    // 场景：认证请求收到跳转时只返回 HTTP 状态，服务关闭后只返回网络错误
    let (_tmp, h, s) = setup("");
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let mut c = conn("a");
    c.kind = Kind::Anthropic;
    c.base_url = format!("http://{}", server.server_addr());
    let location = format!("{}/next", c.base_url);
    update(&h, c).unwrap();
    let worker = std::thread::spawn(move || {
        let req = server
            .recv_timeout(std::time::Duration::from_secs(5))
            .unwrap()
            .unwrap();
        req.respond(
            tiny_http::Response::empty(302)
                .with_header(tiny_http::Header::from_bytes("Location", location).unwrap()),
        )
        .unwrap();
    });
    assert_eq!(test(&h, &s, "a").unwrap(), "HTTP 302");
    worker.join().unwrap();
    assert_eq!(test(&h, &s, "a").unwrap(), "网络错误");
}
