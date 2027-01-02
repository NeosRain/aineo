//! NeoFlow 的 MCP Server（stdio）。工具只调用 neoflow-core，和 CLI、GUI 走同一套逻辑。

pub mod mailbox;
use neoflow_core::install::{self, InstallOptions, UpdateOutcome};
use neoflow_core::projects::experience;
use neoflow_core::{
    action, activity, api, backup, catalog, guide,
    home::Home,
    launch::{self, Launched, Mode, RunState},
    logs, migrate, profile, registry, scaffold, settings, toggle,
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
        tool_router: Server::tool_router() + Server::project_router(),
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
            .with_server_info(Implementation::new("aineo", neoflow_core::version()))
            .with_instructions("管理 NeoFlow 根目录下的软件，支持查询、登记、安装、更新、卸载、启动、停止和查看日志与动态。用 get_settings 查找设置项、开关和操作，用 get_integration_guide 了解接入方法。")
    }
}

#[derive(Deserialize, JsonSchema)]
struct CheckUpdates {
    /// 强制刷新，不复用今天的缓存。
    refresh: Option<bool>,
}

#[derive(Deserialize, JsonSchema)]
struct SearchCatalog {
    query: Option<String>,
    category: Option<String>,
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
#[serde(rename_all = "lowercase")]
enum ActivitySource {
    All,
    Agent,
    Me,
}

#[derive(Deserialize, JsonSchema)]
struct Recent {
    app: Option<String>,
    source: Option<ActivitySource>,
    #[serde(default)]
    failed_only: bool,
    /// 返回条数，默认 50。
    limit: Option<usize>,
}

#[derive(Deserialize, JsonSchema)]
struct ProfileInput {
    id: String,
    /// 本地方案的 TOML 原文，和 catalog_file 二选一。
    profile_text: Option<String>,
    /// list_profiles 返回的 file。
    catalog_file: Option<String>,
}
impl ProfileInput {
    fn load(&self, home: &Home) -> Result<profile::Profile, registry::Error> {
        match (&self.profile_text, &self.catalog_file) {
            (Some(text), None) => profile::parse(text),
            (None, Some(file)) => catalog::profile(home, &self.id, file),
            _ => Err(registry::Error::Invalid {
                path: home.apps_dir().join(&self.id),
                reason: "请在 profile_text 和 catalog_file 中任选一个".into(),
            }),
        }
    }
}

#[derive(Deserialize, JsonSchema)]
struct SetSetting {
    id: String,
    setting: String,
    value: Value,
}
#[derive(Deserialize, JsonSchema)]
struct ConfigId {
    id: String,
    config: String,
}
#[derive(Deserialize, JsonSchema)]
struct WriteConfig {
    id: String,
    config: String,
    text: String,
}
#[derive(Deserialize, JsonSchema)]
struct RestoreBackup {
    id: String,
    config: String,
    backup: String,
}
#[derive(Deserialize, JsonSchema)]
struct SetToggle {
    id: String,
    toggle: String,
    on: bool,
}
#[derive(Deserialize, JsonSchema)]
struct RunAction {
    id: String,
    action: String,
}
#[derive(Deserialize, JsonSchema)]
struct CreateApp {
    name: String,
}
impl Server {
    fn actor(peer: &Peer<RoleServer>) -> String {
        peer.peer_info()
            .filter(|info| !info.client_info.name.trim().is_empty())
            .map_or_else(
                || "mcp".into(),
                |info| format!("mcp:{}", info.client_info.name),
            )
    }

    // 新接口由 core 记录动态，避免重复记录或泄漏配置值。
    async fn change(
        &self,
        peer: Peer<RoleServer>,
        operation: impl FnOnce(&Home) -> Result<Value, registry::Error> + Send + 'static,
    ) -> Result<String, String> {
        let actor = Self::actor(&peer);
        self.read(move |home| activity::with_actor(actor, || operation(home)))
            .await
    }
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
        let actor = Self::actor(&peer);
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
                error: result.as_ref().err().map(ToString::to_string),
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

#[derive(Deserialize, JsonSchema)]
struct SetCategory {
    id: String,
    category: Option<String>,
}
#[derive(Deserialize, JsonSchema)]
struct SetTags {
    id: String,
    tags: Vec<String>,
}

#[derive(Deserialize, JsonSchema)]
struct AppConnection {
    /// 软件 ID
    app: String,
    /// 连接 ID，default 跟随默认，none 不使用
    choice: String,
}

#[derive(Deserialize, JsonSchema)]
struct ExperienceQuery {
    query: String,
}

#[derive(Deserialize, JsonSchema)]
struct DeviceRequest {
    project: String,
    resource: String,
    owner: String,
}
#[derive(Deserialize, JsonSchema)]
struct DeviceReturn {
    ticket: String,
    owner: String,
}

#[tool_router(router = project_router)]
impl Server {
    #[tool(
        description = "按效果描述查找跨项目功能经验，最多三项。用 get_experience 检查原件、适用性和验证依据。",
        annotations(read_only_hint = true)
    )]
    async fn search_experience(
        &self,
        Parameters(args): Parameters<ExperienceQuery>,
    ) -> Result<String, String> {
        self.read(move |h| {
            Ok(json!(
                experience::search(h, &args.query)?
                    .into_iter()
                    .take(3)
                    .map(|item| json!({
                        "id": item.id, "project": item.draft.project, "name": item.name,
                        "title": item.draft.title, "summary": item.draft.summary,
                        "exclude": item.draft.exclude, "approved": item.approved
                    }))
                    .collect::<Vec<_>>()
            ))
        })
        .await
    }

    #[tool(
        description = "查询单条功能经验、原件状态、版本和复用结果。",
        annotations(read_only_hint = true)
    )]
    async fn get_experience(&self, Parameters(args): Parameters<AppId>) -> Result<String, String> {
        self.read(move |h| Ok(json!(experience::get(h, &args.id)?)))
            .await
    }

    #[tool(description = "将可复用实现和有证据的工具、验证信息保存为本机草稿。source 为相对路径。")]
    async fn save_experience(
        &self,
        peer: Peer<RoleServer>,
        Parameters(mut args): Parameters<experience::Draft>,
    ) -> Result<String, String> {
        args.agent = Self::actor(&peer);
        self.change(peer, move |h| Ok(json!(experience::save(h, args, vec![])?)))
            .await
    }

    #[tool(description = "为目标项目记录实际采用结果或放弃复用的理由。")]
    async fn record_reuse(
        &self,
        peer: Peer<RoleServer>,
        Parameters(args): Parameters<experience::Reuse>,
    ) -> Result<String, String> {
        self.change(peer, move |h| Ok(json!(experience::record(h, args)?)))
            .await
    }

    #[tool(
        description = "查询本机项目、已关联资源和设备队列。Skill 路径为本机引用。",
        annotations(read_only_hint = true)
    )]
    async fn list_projects(&self) -> Result<String, String> {
        self.read(|h| Ok(json!(neoflow_core::projects::load(h)?)))
            .await
    }

    #[tool(
        description = "按项目 ID、设备资源 ID 和本次会话独有的 owner 排队。同参数重复查询，只有 position 为 0 才能使用设备。"
    )]
    async fn borrow_device(
        &self,
        peer: Peer<RoleServer>,
        Parameters(a): Parameters<DeviceRequest>,
    ) -> Result<String, String> {
        self.change(peer, move |h| {
            Ok(json!(neoflow_core::projects::borrow(
                h,
                &a.project,
                &a.resource,
                &a.owner
            )?))
        })
        .await
    }

    #[tool(
        description = "结束设备操作并清理本项目测试数据后，用原 ticket 与 owner 归还设备，也可取消自己的排队。"
    )]
    async fn release_device(
        &self,
        peer: Peer<RoleServer>,
        Parameters(a): Parameters<DeviceReturn>,
    ) -> Result<String, String> {
        self.change(peer, move |h| {
            neoflow_core::projects::release(h, &a.ticket, &a.owner)?;
            Ok(json!({"released":a.ticket}))
        })
        .await
    }
}

#[tool_router]
impl Server {
    #[tool(
        description = "检查 GitHub Release 软件和 NeoFlow 的更新，只列出版本变化，不安装",
        annotations(read_only_hint = true)
    )]
    async fn check_updates(
        &self,
        Parameters(args): Parameters<CheckUpdates>,
    ) -> Result<String, String> {
        self.read(move |home| {
            Ok(json!(neoflow_core::updates::check(
                home,
                args.refresh.unwrap_or(false)
            )?))
        })
        .await
    }

    #[tool(
        description = "按关键词和主分类搜索软件目录，返回 GitHub 仓库与安装参数",
        annotations(read_only_hint = true)
    )]
    async fn search_catalog(
        &self,
        Parameters(args): Parameters<SearchCatalog>,
    ) -> Result<String, String> {
        self.read(move |home| {
            let mut index = neoflow_core::catalog::fetch(home, false)?;
            let query = args
                .query
                .as_deref()
                .unwrap_or_default()
                .trim()
                .to_lowercase();
            let category = args.category.as_deref().filter(|v| !v.is_empty());
            index.apps.retain(|item| {
                category.is_none_or(|c| item.category.as_deref() == Some(c))
                    && [&item.id, &item.name, &item.description, &item.repo]
                        .into_iter()
                        .chain(item.category.iter())
                        .chain(&item.tags)
                        .any(|value| value.to_lowercase().contains(&query))
            });
            Ok(json!({"apps":index.apps,"stale":index.stale}))
        })
        .await
    }

    #[tool(
        description = "列出 API 连接和默认标记，只显示是否已存 key",
        annotations(read_only_hint = true)
    )]
    async fn list_connections(&self) -> Result<String, String> {
        self.read(|h| Ok(json!(api::list(h, api::secrets(h).as_ref())?)))
            .await
    }

    #[tool(description = "给软件指定 API 连接、跟随默认或不使用")]
    async fn set_app_connection(
        &self,
        peer: Peer<RoleServer>,
        Parameters(a): Parameters<AppConnection>,
    ) -> Result<String, String> {
        self.write(peer, "set_app_connection", Some(a.app.clone()), move |h| {
            api::set_app(h, &a.app, a.choice.as_str().into())?;
            Ok(json!({"id":a.app,"choice":a.choice}))
        })
        .await
    }

    #[tool(description = "按连接 ID 设置全局默认 API 连接")]
    async fn set_default_connection(
        &self,
        peer: Peer<RoleServer>,
        Parameters(a): Parameters<AppId>,
    ) -> Result<String, String> {
        self.write(peer, "set_default_connection", None, move |h| {
            api::set_default(h, &a.id)?;
            Ok(json!({"default":a.id}))
        })
        .await
    }

    #[tool(
        description = "按连接 ID 请求模型列表，只返回连接检测状态",
        annotations(read_only_hint = true)
    )]
    async fn test_connection(&self, Parameters(a): Parameters<AppId>) -> Result<String, String> {
        self.read(move |h| Ok(json!(api::test(h, api::secrets(h).as_ref(), &a.id)?)))
            .await
    }

    #[tool(
        description = "预演原地登记软件的迁移，列出位置、系统改动及限制",
        annotations(read_only_hint = true)
    )]
    async fn plan_migration(&self, Parameters(a): Parameters<AppId>) -> Result<String, String> {
        self.read(move |home| Ok(json!(migrate::plan(home, &a.id)?)))
            .await
    }
    #[tool(description = "迁移已关闭的免安装软件，保留原件。需要管理员时请本人在桌面或 CLI 操作")]
    async fn migrate_app(
        &self,
        peer: Peer<RoleServer>,
        Parameters(a): Parameters<AppId>,
    ) -> Result<String, String> {
        self.change(peer, move |home| {
            Ok(json!(migrate::run_unattended(home, &a.id)?))
        })
        .await
    }
    #[tool(
        description = "按迁移记录放回原处并还原系统设置，需要管理员时请本人操作",
        annotations(destructive_hint = true)
    )]
    async fn restore_migration(
        &self,
        peer: Peer<RoleServer>,
        Parameters(a): Parameters<AppId>,
    ) -> Result<String, String> {
        self.change(peer, move |home| {
            migrate::restore_unattended(home, &a.id)?;
            Ok(json!({"id":a.id,"restored":true}))
        })
        .await
    }
    #[tool(
        description = "按顺序列出可用主分类",
        annotations(read_only_hint = true)
    )]
    async fn list_categories(&self) -> Result<String, String> {
        self.read(|h| Ok(json!(neoflow_core::prefs::load(h)?.categories)))
            .await
    }
    #[tool(description = "设置软件的主分类，传 null 或省略分类时清空")]
    async fn set_category(
        &self,
        peer: Peer<RoleServer>,
        Parameters(a): Parameters<SetCategory>,
    ) -> Result<String, String> {
        self.write(peer, "set_category", Some(a.id.clone()), move |h| {
            registry::set_category(h, &a.id, a.category)?;
            Ok(json!({"id":a.id}))
        })
        .await
    }
    #[tool(description = "替换软件的全部标签，空数组清空标签")]
    async fn set_tags(
        &self,
        peer: Peer<RoleServer>,
        Parameters(a): Parameters<SetTags>,
    ) -> Result<String, String> {
        self.write(peer, "set_tags", Some(a.id.clone()), move |h| {
            registry::set_tags(h, &a.id, a.tags)?;
            Ok(json!({"id":a.id}))
        })
        .await
    }
    #[tool(
        description = "查看软件设置项、配置文件、开关状态与操作。is_default 为真表示值来自清单声明的默认值，还没写进配置文件。要关掉某个功能，先找开关 ID，再用 set_toggle",
        annotations(read_only_hint = true)
    )]
    async fn get_settings(&self, Parameters(a): Parameters<AppId>) -> Result<String, String> {
        self.read(move |home| Ok(json!(settings::describe(home, &a.id)?)))
            .await
    }
    #[tool(
        description = "列出软件目录中的推荐方案",
        annotations(read_only_hint = true)
    )]
    async fn list_profiles(&self, Parameters(a): Parameters<AppId>) -> Result<String, String> {
        self.read(move |home| Ok(json!(catalog::profiles(home, &a.id)?)))
            .await
    }
    #[tool(
        description = "逐项对比方案，列出改动和跳过原因",
        annotations(read_only_hint = true)
    )]
    async fn preview_profile(
        &self,
        Parameters(a): Parameters<ProfileInput>,
    ) -> Result<String, String> {
        self.read(move |home| Ok(json!(profile::preview(home, &a.id, &a.load(home)?)?)))
            .await
    }
    #[tool(description = "请先用 preview_profile 对比并确认。按文件备份并套用方案，可撤回最近一次")]
    async fn apply_profile(
        &self,
        peer: Peer<RoleServer>,
        Parameters(a): Parameters<ProfileInput>,
    ) -> Result<String, String> {
        self.change(peer, move |home| {
            Ok(json!(profile::apply(home, &a.id, &a.load(home)?)?))
        })
        .await
    }
    #[tool(description = "撤回该软件最近一次套用的配置方案")]
    async fn undo_profile(
        &self,
        peer: Peer<RoleServer>,
        Parameters(a): Parameters<AppId>,
    ) -> Result<String, String> {
        self.change(peer, move |home| {
            profile::undo(home, &a.id)?;
            Ok(json!({"ok":true}))
        })
        .await
    }
    #[tool(
        description = "按 get_settings 的类型和选项传入 JSON 值，快捷键项传标准文本数组且空数组为清空，自动备份。needs_restart 为真时提示用户重启"
    )]
    async fn set_setting(
        &self,
        peer: Peer<RoleServer>,
        Parameters(a): Parameters<SetSetting>,
    ) -> Result<String, String> {
        self.change(peer, move |home| {
            Ok(json!(settings::set(home, &a.id, &a.setting, a.value)?))
        })
        .await
    }
    #[tool(
        description = "按配置文件 ID 读取原文，可能含敏感信息，请仅在需要时读取",
        annotations(read_only_hint = true)
    )]
    async fn read_config(&self, Parameters(a): Parameters<ConfigId>) -> Result<String, String> {
        self.read(move |home| Ok(json!(settings::read_raw(home, &a.id, &a.config)?)))
            .await
    }
    #[tool(description = "传入完整配置原文，校验后备份并替换。只改一项时优先用 set_setting")]
    async fn write_config(
        &self,
        peer: Peer<RoleServer>,
        Parameters(a): Parameters<WriteConfig>,
    ) -> Result<String, String> {
        self.change(peer, move |home| {
            Ok(json!(settings::write_raw(home, &a.id, &a.config, &a.text)?))
        })
        .await
    }
    #[tool(
        description = "列出指定配置文件的备份，按时间倒序，name 可用于还原",
        annotations(read_only_hint = true)
    )]
    async fn list_backups(&self, Parameters(a): Parameters<ConfigId>) -> Result<String, String> {
        self.read(move |home| Ok(json!(backup::list(home, &a.id, &a.config)?)))
            .await
    }
    #[tool(description = "用 list_backups 返回的备份名还原指定配置文件，先备份当前内容")]
    async fn restore_backup(
        &self,
        peer: Peer<RoleServer>,
        Parameters(a): Parameters<RestoreBackup>,
    ) -> Result<String, String> {
        self.change(peer, move |home| {
            Ok(json!(backup::restore(home, &a.id, &a.config, &a.backup)?))
        })
        .await
    }
    #[tool(
        description = "按 get_settings 查到的开关 ID 和布尔值 on 打开或关闭功能，可能启停进程或改变开机自启。提示接管自启时由用户本人在桌面或 CLI 授权，MCP 不提权"
    )]
    async fn set_toggle(
        &self,
        peer: Peer<RoleServer>,
        Parameters(a): Parameters<SetToggle>,
    ) -> Result<String, String> {
        self.change(peer, move |home| {
            Ok(json!(toggle::set(
                home,
                &toggle::SystemHost,
                &a.id,
                &a.toggle,
                a.on
            )?))
        })
        .await
    }
    #[tool(
        description = "按 get_settings 列出的操作 ID 执行一次程序，检查退出码、输出和超时标记 timed_out"
    )]
    async fn run_action(
        &self,
        peer: Peer<RoleServer>,
        Parameters(a): Parameters<RunAction>,
    ) -> Result<String, String> {
        self.change(peer, move |home| {
            Ok(json!(action::run(home, &a.id, &a.action)?))
        })
        .await
    }
    #[tool(
        description = "按名字创建软件文件夹、清单模板与 AINEO.md，在 app 子目录开发，已有 ID 不覆盖"
    )]
    async fn create_app(
        &self,
        peer: Peer<RoleServer>,
        Parameters(a): Parameters<CreateApp>,
    ) -> Result<String, String> {
        self.write(peer, "create_app", None, move |home| {
            let app = scaffold::new_app(home, &a.name)?;
            Ok(json!({"id":app.manifest.id,"dir":app.dir}))
        })
        .await
    }
    #[tool(
        description = "获取 NeoFlow 接入规范、字段表和完整清单示例，开发或适配软件前先阅读",
        annotations(read_only_hint = true)
    )]
    async fn get_integration_guide(&self) -> Result<String, String> {
        Ok(json!(guide::GUIDE).to_string())
    }
    #[tool(
        description = "读取托盘菜单，包含运行状态和可用的菜单项。adapted 只表示软件从 NeoFlow 启动时是否让出托盘图标",
        annotations(read_only_hint = true)
    )]
    async fn get_tray_menu(&self) -> Result<String, String> {
        self.read(|home| Ok(json!(neoflow_core::tray::menu(home))))
            .await
    }
    #[tool(
        description = "列出已登记的软件、运行状态和扫描错误",
        annotations(read_only_hint = true)
    )]
    async fn list_apps(&self) -> Result<String, String> {
        self.read(|home| {
            let mut scan = registry::scan(home);
            let mut apps = Vec::new();
            let host = toggle::BatchHost::default();
            for app in scan.apps {
                let m = app.manifest;
                let state = match launch::try_status_with_host(home, &host, &m.id) {
                    Ok(state) => state,
                    Err(error) => {
                        scan.errors.push(registry::ScanError {
                            folder: m.id.clone(),
                            reason: error.to_string(),
                        });
                        RunState::Stopped
                    }
                };
                let mut row=json!({
                    "id": m.id, "name": m.name, "version": m.version, "description": m.description,
                    "tags": m.tags, "source": m.source.kind(), "cwd": m.run.cwd,
                    "running": state.is_running(), "external": state.is_external()
 });
 if let Some(n)=m.category{row["category"]=json!(n);}
 if let Some(url)=m.homepage{row["homepage"]=json!(url);}
 apps.push(row);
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
            let state = launch::try_status(home, &args.id)?;
            info["running"] = json!(state.is_running());
            info["external"] = json!(state.is_external());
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
        self.read(move |home| {
            let source = match args.source.unwrap_or(ActivitySource::All) {
                ActivitySource::All => activity::Source::All,
                ActivitySource::Agent => activity::Source::Agent,
                ActivitySource::Me => activity::Source::Me,
            };
            Ok(json!(
                activity::query(
                    home,
                    activity::Filter {
                        app: args.app,
                        source,
                        failed_only: args.failed_only,
                        limit: args.limit.unwrap_or(50),
                        before: None
                    }
                )?
                .records
            ))
        })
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
