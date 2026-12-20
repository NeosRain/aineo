//! API 连接。只有显式解析和启动注入才将凭据交给调用方。
mod secrets;
pub use secrets::{KeyringSecrets, Secrets, secrets};
#[cfg(test)]
mod tests;

use crate::{
    home::Home,
    id::is_valid_id,
    prefs::atomic_write,
    registry::{self, Result as ApiResult, checked_child, invalid, io_error},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};
use toml_edit::{ArrayOfTables, DocumentMut, Item, Table, Value};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Openai,
    Anthropic,
    Other,
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Openai => "openai",
            Self::Anthropic => "anthropic",
            Self::Other => "other",
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Connection {
    pub id: String,
    pub name: String,
    pub kind: Kind,
    pub base_url: String,
    pub model: Option<String>,
}

impl Connection {
    fn validate(&self, path: &Path) -> ApiResult<()> {
        let id = &self.id;
        if !is_valid_id(id) || matches!(id.as_str(), "none" | "default") {
            return Err(invalid(path, format!("连接 ID「{id}」无效或为保留字")));
        }
        if self.name.trim().is_empty() {
            return Err(invalid(path, format!("连接「{id}」名称不能为空")));
        }
        let url = &self.base_url;
        if !(url.starts_with("https://") || url.starts_with("http://"))
            || url.contains(['?', '#'])
            || !url.parse::<ureq::http::Uri>().is_ok_and(|uri| {
                uri.host().is_some_and(|h| !h.is_empty())
                    && uri.authority().is_some_and(|a| !a.as_str().contains('@'))
            })
        {
            return Err(invalid(
                path,
                format!("连接「{id}」需要 http:// 或 https:// 地址，不能带凭据、查询参数或片段"),
            ));
        }
        Ok(())
    }
}

#[derive(Serialize)]
pub struct ConnectionInfo {
    #[serde(flatten)]
    pub conn: Connection,
    pub has_key: bool,
    pub is_default: bool,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Config {
    default: Option<String>,
    connection: Vec<Connection>,
    apps: BTreeMap<String, String>,
}

struct Store {
    path: PathBuf,
    doc: DocumentMut,
    config: Config,
}

impl Store {
    fn load(home: &Home) -> ApiResult<Self> {
        let path = dunce::canonicalize(&home.root)
            .map_err(io_error(&home.root))?
            .join("connections.toml");
        let text = if checked_child(&path)?.is_some() {
            fs::read_to_string(&path).map_err(io_error(&path))?
        } else {
            String::new()
        };
        let bad = || {
            invalid(
                &path,
                "API 连接文件格式错误，请检查 default、[[connection]] 和 [apps]",
            )
        };
        let doc: DocumentMut = text.parse().map_err(|_| bad())?;
        let config: Config = toml::from_str(&text).map_err(|_| bad())?;
        if doc
            .get("connection")
            .is_some_and(|v| !v.is_array_of_tables())
            || doc.get("apps").is_some_and(|v| !v.is_table())
        {
            return Err(bad());
        }
        for (i, c) in config.connection.iter().enumerate() {
            c.validate(&path)?;
            if config.connection[..i].iter().any(|prev| prev.id == c.id) {
                return Err(invalid(&path, format!("连接「{}」重复", c.id)));
            }
        }
        Ok(Self { path, doc, config })
    }
    fn find(&self, id: &str) -> ApiResult<&Connection> {
        self.config
            .connection
            .iter()
            .find(|c| c.id == id)
            .ok_or_else(|| invalid(&self.path, format!("没有这个 API 连接：{id}")))
    }
    fn save(&self) -> ApiResult<()> {
        atomic_write(&self.path, &self.doc.to_string())
    }
    fn tables(&mut self) -> &mut ArrayOfTables {
        self.doc
            .entry("connection")
            .or_insert_with(|| Item::ArrayOfTables(ArrayOfTables::new()))
            .as_array_of_tables_mut()
            .expect("已验证 [[connection]]")
    }
}

fn put(table: &mut Table, field: &str, text: &str) {
    let mut value = Value::from(text);
    if let Some(old) = table.get_mut(field).and_then(Item::as_value_mut) {
        *value.decor_mut() = old.decor().clone();
        *old = value;
    } else {
        table[field] = Item::Value(value);
    }
}

fn write_conn(table: &mut Table, c: &Connection) {
    put(table, "id", &c.id);
    put(table, "name", &c.name);
    put(table, "kind", c.kind.as_str());
    put(table, "base_url", &c.base_url);
    if let Some(model) = &c.model {
        put(table, "model", model)
    } else {
        table.remove("model");
    }
}

pub fn add(home: &Home, c: Connection) -> ApiResult<()> {
    fs::create_dir_all(&home.root).map_err(io_error(&home.root))?;
    let mut store = Store::load(home)?;
    c.validate(&store.path)?;
    if store.config.connection.iter().any(|old| old.id == c.id) {
        return Err(invalid(&store.path, format!("连接「{}」已存在", c.id)));
    }
    let mut table = Table::new();
    write_conn(&mut table, &c);
    store.tables().push(table);
    store.save()
}

pub fn list(home: &Home, s: &dyn Secrets) -> ApiResult<Vec<ConnectionInfo>> {
    if !home.root.try_exists().map_err(io_error(&home.root))? {
        return Ok(vec![]);
    }
    let store = Store::load(home)?;
    store
        .config
        .connection
        .into_iter()
        .map(|conn| {
            let has_key = s
                .get(&conn.id)
                .map_err(|e| invalid(&store.path, e))?
                .is_some();
            Ok(ConnectionInfo {
                is_default: store.config.default.as_ref() == Some(&conn.id),
                conn,
                has_key,
            })
        })
        .collect()
}

pub fn set_key(home: &Home, s: &dyn Secrets, id: &str, key: &str) -> ApiResult<()> {
    let store = Store::load(home)?;
    store.find(id)?;
    if key.trim().is_empty() || key.contains(['\r', '\n', '\0']) {
        return Err(invalid(
            &store.path,
            format!("连接「{id}」需要非空单行 key"),
        ));
    }
    s.set(id, key).map_err(|e| invalid(&store.path, e))
}

pub fn set_default(home: &Home, id: &str) -> ApiResult<()> {
    let mut store = Store::load(home)?;
    store.find(id)?;
    put(store.doc.as_table_mut(), "default", id);
    store.save()
}

pub enum Choice<'a> {
    Default,
    None,
    Conn(&'a str),
}
impl<'a> From<&'a str> for Choice<'a> {
    fn from(id: &'a str) -> Self {
        match id {
            "default" => Self::Default,
            "none" => Self::None,
            _ => Self::Conn(id),
        }
    }
}

#[derive(Serialize)]
pub struct AppOptions {
    pub kinds: Vec<Kind>,
    pub choice: String,
    pub connections: Vec<AppConnection>,
}

#[derive(Serialize)]
pub struct AppConnection {
    pub id: String,
    pub name: String,
    pub kind: Kind,
    pub is_default: bool,
}

/// 详情页只需要名称和类型，不打开凭据管理器。
pub fn app_options(home: &Home, app: &str) -> ApiResult<Option<AppOptions>> {
    let Some(api) = registry::info(home, app)?.manifest.api else {
        return Ok(None);
    };
    let mut config = Store::load(home)?.config;
    let choice = config.apps.remove(app).unwrap_or_else(|| "default".into());
    let connections = config
        .connection
        .into_iter()
        .map(|c| AppConnection {
            is_default: config.default.as_ref() == Some(&c.id),
            id: c.id,
            name: c.name,
            kind: c.kind,
        })
        .collect();
    Ok(Some(AppOptions {
        kinds: api.kinds,
        choice,
        connections,
    }))
}

pub fn set_app(home: &Home, app: &str, choice: Choice<'_>) -> ApiResult<()> {
    let software = registry::info(home, app)?;
    let api = software.manifest.api.ok_or_else(|| {
        invalid(
            &software.dir.join("aineo.toml"),
            format!("软件「{app}」没有声明 [api]"),
        )
    })?;
    let mut store = Store::load(home)?;
    if let Choice::Conn(id) = choice
        && !api.accepts(store.find(id)?.kind)
    {
        return Err(invalid(
            &store.path,
            format!("软件「{app}」不支持连接「{id}」的类型"),
        ));
    }
    let apps = store
        .doc
        .entry("apps")
        .or_insert_with(|| Item::Table(Table::new()))
        .as_table_mut()
        .expect("已验证 [apps]");
    match choice {
        Choice::Default => {
            apps.remove(app);
        }
        Choice::None => put(apps, app, "none"),
        Choice::Conn(id) => put(apps, app, id),
    }
    store.save()
}

// 不派生 Debug 或 Serialize，防止整段打印或作为工具结果返回。
pub struct Resolved {
    pub conn: Connection,
    pub key: String,
}

pub fn resolve(home: &Home, s: &dyn Secrets, app: &str) -> ApiResult<Option<Resolved>> {
    let Some(api) = registry::info(home, app)?.manifest.api else {
        return Ok(None);
    };
    resolve_for(home, s, app, &api)
}

fn resolve_for(
    home: &Home,
    s: &dyn Secrets,
    app: &str,
    api: &crate::manifest::Api,
) -> ApiResult<Option<Resolved>> {
    let store = Store::load(home)?;
    let Some(id) = store.config.apps.get(app).or(store.config.default.as_ref()) else {
        return Ok(None);
    };
    if id == "none" {
        return Ok(None);
    }
    let conn = store.find(id)?;
    if !api.accepts(conn.kind) {
        return Ok(None);
    }
    let key = s.get(id).map_err(|e| invalid(&store.path, e))?;
    Ok(key.map(|key| Resolved {
        conn: conn.clone(),
        key,
    }))
}

pub fn env_for(home: &Home, s: &dyn Secrets, app: &str) -> ApiResult<Vec<(String, String)>> {
    let software = registry::info(home, app)?;
    launch_env(home, s, &software.manifest)
}

pub(crate) fn launch_env(
    home: &Home,
    s: &dyn Secrets,
    manifest: &crate::manifest::Manifest,
) -> ApiResult<Vec<(String, String)>> {
    let Some(api) = &manifest.api else {
        return Ok(vec![]);
    };
    let Some(Resolved { conn, key }) = resolve_for(home, s, &manifest.id, api)? else {
        return Ok(vec![]);
    };
    let [base_env, key_env, model_env] = api.names();
    let mut vars = vec![(base_env.into(), conn.base_url), (key_env.into(), key)];
    if let Some(model) = conn.model {
        vars.push((model_env.into(), model))
    }
    Ok(vars)
}

pub fn connection(home: &Home, id: &str) -> ApiResult<Connection> {
    Store::load(home)?.find(id).cloned()
}

pub fn update(home: &Home, c: Connection) -> ApiResult<()> {
    let mut store = Store::load(home)?;
    c.validate(&store.path)?;
    store.find(&c.id)?;
    for table in store.tables().iter_mut() {
        if table["id"].as_str() == Some(&c.id) {
            write_conn(table, &c);
            break;
        }
    }
    store.save()
}

pub fn remove(home: &Home, s: &dyn Secrets, id: &str) -> ApiResult<()> {
    let mut store = Store::load(home)?;
    store.find(id)?;
    store.tables().retain(|t| t["id"].as_str() != Some(id));
    if store.config.default.as_deref() == Some(id) {
        store.doc.remove("default");
    }
    if let Some(apps) = store.doc.get_mut("apps").and_then(Item::as_table_mut) {
        apps.retain(|_, value| value.as_str() != Some(id));
    }
    // 凭据删除失败时保留连接，避免再添加同名连接时意外复用旧 key。
    s.delete(id).map_err(|e| invalid(&store.path, e))?;
    store.save()
}

/// 不跟随重定向，不回显响应、请求头或底层错误文本。
pub fn test(home: &Home, s: &dyn Secrets, id: &str) -> ApiResult<String> {
    let store = Store::load(home)?;
    let conn = store.find(id)?;
    let config = ureq::Agent::config_builder()
        .max_redirects(0)
        .http_status_as_error(false)
        .timeout_global(Some(std::time::Duration::from_secs(15)))
        .build();
    let agent = ureq::Agent::new_with_config(config);
    let mut request = agent.get(format!("{}/models", conn.base_url.trim_end_matches('/')));
    if conn.kind != Kind::Other {
        let key = s
            .get(id)
            .map_err(|e| invalid(&store.path, e))?
            .ok_or_else(|| invalid(&store.path, format!("连接「{id}」未设 key")))?;
        let (name, value) = match conn.kind {
            Kind::Anthropic => {
                request = request.header("anthropic-version", "2023-06-01");
                ("x-api-key", key)
            }
            _ => ("Authorization", format!("Bearer {key}")),
        };
        let mut header = ureq::http::HeaderValue::from_str(&value)
            .map_err(|_| invalid(&store.path, format!("连接「{id}」的 key 格式无效")))?;
        header.set_sensitive(true);
        request = request.header(name, header);
    }
    Ok(match request.call() {
        Ok(r) if r.status().is_success() => "通".into(),
        Ok(r) => format!("HTTP {}", r.status().as_u16()),
        Err(_) => "网络错误".into(),
    })
}
