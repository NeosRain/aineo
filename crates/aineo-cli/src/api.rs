use aineo_core::{
    api::{self, Connection, Kind},
    home::Home,
};
use clap::Subcommand;
use serde_json::json;

fn kind(value: &str) -> Result<Kind, String> {
    serde_json::from_value(json!(value)).map_err(|_| "类型应为 openai、anthropic 或 other".into())
}

#[derive(Subcommand)]
pub enum Api {
    /// 列出连接及凭据状态
    List,
    /// 添加连接，另用 key 命令保存凭据
    Add {
        id: String,
        #[arg(long)]
        name: String,
        #[arg(long,value_parser=kind)]
        kind: Kind,
        #[arg(long)]
        base_url: String,
        #[arg(long)]
        model: Option<String>,
    },
    /// 编辑指定字段，传空模型名清空模型
    Edit {
        id: String,
        #[arg(long)]
        name: Option<String>,
        #[arg(long,value_parser=kind)]
        kind: Option<Kind>,
        #[arg(long)]
        base_url: Option<String>,
        #[arg(long)]
        model: Option<String>,
    },
    /// 删除连接及其凭据
    Rm { id: String },
    /// 设置默认连接
    Default { id: String },
    /// 为软件选择连接 ID、default（跟随默认）或 none（不使用）
    Use { app: String, choice: String },
    /// 请求模型列表检测连接
    Test { id: String },
    /// 从标准输入读取一行，保存到 Windows 凭据管理器
    Key { id: String },
    /// 为外部启动的软件取值，输出含明文 key，请勿记录
    Get {
        app: String,
        #[arg(long)]
        json: bool,
    },
}

pub fn run(home: &Home, command: Api) -> Result<(), Box<dyn std::error::Error>> {
    let secrets = api::secrets(home);
    let s = secrets.as_ref();
    match command {
        Api::List => {
            for info in api::list(home, s)? {
                let c = info.conn;
                println!(
                    "{}  {}  {}  {}  {}  {}{}",
                    c.id,
                    c.name,
                    c.kind.as_str(),
                    c.base_url,
                    c.model.as_deref().unwrap_or("-"),
                    if info.has_key {
                        "已存 key"
                    } else {
                        "未设 key"
                    },
                    if info.is_default { "  默认" } else { "" }
                );
            }
        }
        Api::Add {
            id,
            name,
            kind,
            base_url,
            model,
        } => api::add(
            home,
            Connection {
                id,
                name,
                kind,
                base_url,
                model: model.filter(|m| !m.is_empty()),
            },
        )?,
        Api::Edit {
            id,
            name,
            kind,
            base_url,
            model,
        } => {
            let mut c = api::connection(home, &id)?;
            if let Some(name) = name {
                c.name = name;
            }
            if let Some(kind) = kind {
                c.kind = kind;
            }
            if let Some(url) = base_url {
                c.base_url = url;
            }
            if let Some(model) = model {
                c.model = (!model.is_empty()).then_some(model);
            }
            api::update(home, c)?;
        }
        Api::Rm { id } => api::remove(home, s, &id)?,
        Api::Default { id } => api::set_default(home, &id)?,
        Api::Use { app, choice } => aineo_core::activity::record_result(
            home,
            &app,
            "set_app_connection",
            api::set_app(home, &app, choice.as_str().into()),
        )?,
        Api::Test { id } => println!("{}", api::test(home, s, &id)?),
        Api::Key { id } => {
            let mut line = String::new();
            std::io::stdin()
                .read_line(&mut line)
                .map_err(|_| format!("连接「{id}」无法从标准输入读取 key"))?;
            api::set_key(home, s, &id, line.trim_end_matches(['\n', '\r']))?;
        }
        Api::Get { app, json } => match api::resolve(home, s, &app)? {
            Some(api::Resolved { conn, key }) if json => println!(
                "{}",
                json!({"base_url":conn.base_url,"model":conn.model,"key":key})
            ),
            Some(api::Resolved { conn, key }) => println!(
                "base_url={}\nmodel={}\nkey={key}",
                conn.base_url,
                conn.model.unwrap_or_default()
            ),
            None if json => println!("null"),
            None => println!("软件「{app}」没有可用的 API 连接"),
        },
    }
    Ok(())
}
