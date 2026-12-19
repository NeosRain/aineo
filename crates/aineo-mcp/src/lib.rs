//! aineo 的 MCP Server（stdio）。工具只调用 aineo-core，和 CLI、GUI 走同一套逻辑。

use aineo_core::install::{self, InstallOptions, UpdateOutcome};
use aineo_core::{
    activity,
    home::Home,
    launch::{self, Launched, Mode, RunState},
    logs, registry,
};
use rmcp::{
    Peer, RoleServer, ServerHandler, ServiceExt,
    handler::server::{router::tool::ToolRouter, wrapper::Parameters},
    model::{Implementation, ServerCapabilities, ServerConfig},
    service::QuitReason,
    tool, tool_handler, tool_router, transport,
};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::time::SystemTime;

pub async fn serve(home: Home) -> Result<(), Box<dyn std::error::Error>> {
    let server = Server {
        home,
        tool_router: Server::tool_router(),
    };
    let service = server
        .serve(transport::stdio())
        .await
        .map_err(|e| format!("MCP 初始化失败：{e}"))?;
    match service.waiting().await? {
        QuitReason::JoinError(error) => Err(format!("MCP 服务异常：{error}").into()),
        _ => Ok(()),
    }
}

struct Server {
    home: Home,
    tool_router: ToolRouter<Self>,
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for Server {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("aineo", aineo_core::version()))
            .with_instructions("管理 aineo 根目录下的软件，支持查询、登记、安装、更新、卸载、启动、停止和查看日志与动态。")
    }
}

#[derive(Deserialize, JsonSchema)]
struct AppId {
    id: String,
}

#[derive(Deserialize, JsonSchema)]
struct ReadLogs {
    id: String,
    /// 读取末尾行数，默认 100，最多 2000。
    lines: Option<usize>,
}

#[derive(Deserialize, JsonSchema)]
struct Register {
    /// 软件所在的文件夹。
    path: PathBuf,
    id: Option<String>,
    /// 入口命令，可包含参数。
    entry: Option<String>,
    /// 是否拷贝本体，默认原地登记。
    #[serde(default)]
    copy: bool,
}

#[derive(Deserialize, JsonSchema)]
struct Install {
    /// owner/name 或 GitHub 仓库地址。
    repo: String,
    id: Option<String>,
    /// Release 资产文件名。
    asset: Option<String>,
    entry: Option<String>,
    /// 允许安装缺少 SHA256 校验值的资产，默认关闭。
    #[serde(default)]
    no_verify: bool,
}

#[derive(Deserialize, JsonSchema)]
struct Uninstall {
    id: String,
    /// 是否一并删除软件配置，默认保留。
    #[serde(default)]
    purge: bool,
}

#[derive(Deserialize, JsonSchema)]
struct Recent {
    /// 返回条数，默认 50。
    limit: Option<usize>,
}

impl Server {
    async fn read(
        &self,
        operation: impl FnOnce(&Home) -> Result<Value, registry::Error> + Send + 'static,
    ) -> Result<String, String> {
        let home = self.home.clone();
        tokio::task::spawn_blocking(move || {
            operation(&home)
                .map(|value| value.to_string())
                .map_err(|e| e.to_string())
        })
        .await
        .map_err(|e| format!("查询软件数据失败：{e}"))?
    }

    // 核心操作和追加动态放在同一阻塞任务，客户端断开也能记完结果。
    async fn write(
        &self,
        peer: Peer<RoleServer>,
        action: &'static str,
        id: Option<String>,
        operation: impl FnOnce(&Home) -> Result<Value, registry::Error> + Send + 'static,
    ) -> Result<String, String> {
        let home = self.home.clone();
        let actor = peer
            .peer_info()
            .filter(|info| !info.client_info.name.trim().is_empty())
            .map_or_else(
                || "mcp".into(),
                |info| format!("mcp:{}", info.client_info.name),
            );
        tokio::task::spawn_blocking(move || {
            let result = operation(&home);
            let time = SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .map_err(|e| format!("无法获取动态时间：{e}"))?
                .as_secs();
            let (app, detail) = match &result {
                Ok(value) => (value["id"].as_str().map(str::to_owned), value.to_string()),
                Err(error) => (id, error.to_string()),
            };
            let record = activity::Record {
                time,
                actor,
                action: action.into(),
                app,
                ok: result.is_ok(),
                detail,
            };
            if let Err(e) = activity::append(&home, &record) {
                return Err(format!("操作结果：{}；记录动态失败：{e}", record.detail));
            }
            if record.ok {
                Ok(record.detail)
            } else {
                Err(record.detail)
            }
        })
        .await
        .map_err(|e| format!("执行 {action} 失败：{e}"))?
    }
}

#[tool_router]
impl Server {
    #[tool(
        description = "列出已登记的软件、运行状态和扫描错误",
        annotations(read_only_hint = true)
    )]
    async fn list_apps(&self) -> Result<String, String> {
        self.read(|home| {
            let mut scan = registry::scan(home);
            let mut apps = Vec::new();
            for app in scan.apps {
                let m = app.manifest;
                let running = match launch::try_status(home, &m.id) {
                    Ok(state) => matches!(state, RunState::Running { .. }),
                    Err(error) => {
                        scan.errors.push(registry::ScanError {
                            folder: m.id.clone(),
                            reason: error.to_string(),
                        });
                        false
                    }
                };
                apps.push(json!({
                    "id": m.id, "name": m.name, "version": m.version, "description": m.description,
                    "tags": m.tags, "source": m.source.kind(), "cwd": m.run.cwd, "running": running
                }));
            }
            Ok(json!({"apps":apps,"errors":scan.errors}))
        })
        .await
    }

    #[tool(
        description = "查看软件完整清单、运行状态和最近 20 行日志",
        annotations(read_only_hint = true)
    )]
    async fn get_app(&self, Parameters(args): Parameters<AppId>) -> Result<String, String> {
        self.read(move |home| {
            let mut info = json!(registry::info(home, &args.id)?.manifest);
            info["running"] = json!(matches!(
                launch::try_status(home, &args.id)?,
                RunState::Running { .. }
            ));
            info["logs"] = json!(logs::tail(home, &args.id, 20)?);
            Ok(info)
        })
        .await
    }

    #[tool(
        description = "读取软件最近一次后台运行的日志末尾",
        annotations(read_only_hint = true)
    )]
    async fn read_logs(&self, Parameters(args): Parameters<ReadLogs>) -> Result<String, String> {
        self.read(move |home| {
            let lines = args.lines.unwrap_or(100).min(2000);
            Ok(json!(logs::tail(home, &args.id, lines)?))
        })
        .await
    }

    #[tool(
        description = "按时间倒序查看最近的软件操作动态",
        annotations(read_only_hint = true)
    )]
    async fn recent_activity(
        &self,
        Parameters(args): Parameters<Recent>,
    ) -> Result<String, String> {
        self.read(move |home| Ok(json!(activity::recent(home, args.limit.unwrap_or(50))?)))
            .await
    }

    #[tool(description = "原地登记本地软件文件夹，或拷贝本体后登记")]
    async fn register_app(
        &self,
        peer: Peer<RoleServer>,
        Parameters(args): Parameters<Register>,
    ) -> Result<String, String> {
        self.write(peer, "register_app", args.id.clone(), move |home| {
            let app = registry::register(
                home,
                &args.path,
                registry::RegisterOptions {
                    id: args.id,
                    entry: args.entry,
                    copy: args.copy,
                },
            )?;
            Ok(json!({"id":app.manifest.id}))
        })
        .await
    }

    #[tool(description = "在后台启动已登记的软件")]
    async fn launch_app(
        &self,
        peer: Peer<RoleServer>,
        Parameters(args): Parameters<AppId>,
    ) -> Result<String, String> {
        self.write(
            peer,
            "launch_app",
            Some(args.id.clone()),
            move |home| match launch::launch(home, &args.id, Mode::Detached)? {
                Launched::Detached { pid } => Ok(json!({"id":args.id,"pid":pid})),
                Launched::Exited { code } => Ok(json!({"id":args.id,"code":code})),
            },
        )
        .await
    }

    #[tool(description = "停止后台运行的软件")]
    async fn stop_app(
        &self,
        peer: Peer<RoleServer>,
        Parameters(args): Parameters<AppId>,
    ) -> Result<String, String> {
        self.write(peer, "stop_app", Some(args.id.clone()), move |home| {
            launch::stop(home, &args.id)?;
            Ok(json!({"id":args.id}))
        })
        .await
    }

    #[tool(description = "从 GitHub 安装软件，默认要求校验 Release 资产")]
    async fn install_app(
        &self,
        peer: Peer<RoleServer>,
        Parameters(args): Parameters<Install>,
    ) -> Result<String, String> {
        self.write(peer, "install_app", args.id.clone(), move |home| {
            let app = install::install(
                home,
                &args.repo,
                InstallOptions {
                    id: args.id,
                    asset: args.asset,
                    entry: args.entry,
                    no_verify: args.no_verify,
                },
            )?;
            Ok(json!({"id":app.manifest.id,"version":app.manifest.version}))
        })
        .await
    }

    #[tool(description = "更新从 GitHub 安装的软件")]
    async fn update_app(
        &self,
        peer: Peer<RoleServer>,
        Parameters(args): Parameters<AppId>,
    ) -> Result<String, String> {
        self.write(peer, "update_app", Some(args.id.clone()), move |home| {
            Ok(match install::update(home, &args.id)? {
                UpdateOutcome::UpToDate => json!({"id":args.id,"updated":false}),
                UpdateOutcome::Updated { from, to } => {
                    json!({"id":args.id,"updated":true,"from":from,"to":to})
                }
            })
        })
        .await
    }

    #[tool(
        description = "卸载软件，可选择一并删除软件配置",
        annotations(destructive_hint = true)
    )]
    async fn uninstall_app(
        &self,
        peer: Peer<RoleServer>,
        Parameters(args): Parameters<Uninstall>,
    ) -> Result<String, String> {
        self.write(peer, "uninstall_app", Some(args.id.clone()), move |home| {
            registry::uninstall(home, &args.id, args.purge)?;
            Ok(json!({"id":args.id}))
        })
        .await
    }
}
