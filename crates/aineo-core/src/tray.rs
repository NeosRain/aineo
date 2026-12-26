//! 桌面、CLI 和 MCP 共用的托盘菜单。
mod fold;
pub use fold::*;
#[cfg(test)]
pub(crate) mod tests;
use crate::{
    home::Home,
    launch,
    manifest::Kind,
    registry::{self, Result},
    settings, toggle,
};
use serde::Serialize;
use serde_json::Value;

#[derive(Serialize)]
pub struct TrayApp {
    pub id: String,
    pub name: String,
    pub adapted: bool,
    pub running: bool,
    pub items: Vec<Entry>,
}
#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Entry {
    Group {
        label: String,
        symbol: &'static str,
        items: Vec<Item>,
    },
    #[serde(untagged)]
    Item(Item),
}
#[derive(Serialize)]
pub struct Item {
    pub label: String,
    pub enabled: bool,
    #[serde(flatten)]
    pub kind: ItemKind,
}
#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ItemKind {
    OpenUi,
    Launch,
    Stop,
    Toggle {
        key: String,
        checked: bool,
    },
    Bool {
        key: String,
        checked: bool,
    },
    Select {
        key: String,
        options: Vec<OptionItem>,
    },
    Action {
        key: String,
    },
    Detail,
}
#[derive(Serialize)]
pub struct OptionItem {
    pub label: String,
    pub value: Value,
    pub checked: bool,
}

pub fn update_label(count: usize) -> Option<String> {
    (count > 0).then(|| format!("有 {count} 个更新"))
}

pub fn tooltip(running: usize, updates: usize) -> String {
    match (running, updates) {
        (0, 0) => "aineo".into(),
        (_, 0) => format!("aineo（{running} 个运行中）"),
        (0, _) => format!("aineo（{updates} 个更新）"),
        _ => format!("aineo（{running} 个运行中，{updates} 个更新）"),
    }
}

pub fn menu(home: &Home) -> Vec<TrayApp> {
    menu_with_host(home, &toggle::SystemHost)
}
pub fn menu_with_host(home: &Home, host: &dyn toggle::Host) -> Vec<TrayApp> {
    let scan = registry::scan(home);
    for e in scan.errors {
        eprintln!("托盘跳过软件「{}」：{}", e.folder, e.reason);
    }
    let mut apps = vec![];
    for app in scan.apps {
        let m = app.manifest;
        let id = m.id;
        let running = match launch::try_status_with_host(home, host, &id) {
            Ok(s) => s.is_running(),
            Err(e) => {
                eprintln!("无法查询软件「{id}」的运行状态：{e}");
                false
            }
        };
        if !running && m.ui.is_none() && m.toggle.is_empty() && m.action.is_empty() {
            continue;
        }
        let adapted = m.tray;
        let name = if adapted {
            m.name
        } else {
            format!("{}（未适配）", m.name)
        };
        let mut items = Vec::new();
        if m.ui.is_some() {
            items.push(Entry::Item(Item {
                label: "打开界面".into(),
                enabled: true,
                kind: ItemKind::OpenUi,
            }));
        }
        items.push(Entry::Item(Item {
            label: if running { "停止" } else { "启动" }.into(),
            enabled: true,
            kind: if running {
                ItemKind::Stop
            } else {
                ItemKind::Launch
            },
        }));
        match settings::describe_with_host(home, host, &id) {
            Ok(view) => append_features(&mut items, view, adapted, &id),
            Err(e) => eprintln!("无法读取软件「{id}」的托盘功能：{e}"),
        }
        items.push(Entry::Item(Item {
            label: "打开详情".into(),
            enabled: true,
            kind: ItemKind::Detail,
        }));
        apps.push(TrayApp {
            id,
            name,
            adapted,
            running,
            items,
        });
    }
    apps
}

fn append_features(items: &mut Vec<Entry>, view: settings::AppSettings, enabled: bool, id: &str) {
    let mut features = Vec::new();
    let mut add = |group, label, kind| {
        features.push((
            group,
            Item {
                label,
                kind,
                enabled,
            },
        ));
    };
    for t in view.toggles {
        for e in t.parts.iter().filter_map(|p| p.error.as_ref()) {
            eprintln!("软件「{id}」开关「{}」：{e}", t.label);
        }
        let label = if t.state == "mixed" {
            format!("{}（部分开启）", t.label)
        } else {
            t.label
        };
        add(
            t.group,
            label,
            ItemKind::Toggle {
                key: t.id,
                checked: t.state == "on",
            },
        );
    }
    for c in view.configs {
        if let Some(e) = c.error {
            eprintln!("软件「{id}」配置「{}」：{e}", c.path.display());
        }
        for s in c.settings {
            let key = s.id;
            let kind = match s.kind {
                Kind::Bool => ItemKind::Bool {
                    key,
                    checked: s.value == true,
                },
                Kind::Select => {
                    // 与详情页一样，选项值重复时只勾选最先匹配的一个。
                    let current = s.options.iter().position(|o| o.value == s.value);
                    let options = s
                        .options
                        .into_iter()
                        .enumerate()
                        .map(|(index, o)| OptionItem {
                            label: o.label,
                            checked: Some(index) == current,
                            value: o.value,
                        })
                        .collect();
                    ItemKind::Select { key, options }
                }
                _ => continue,
            };
            add(s.group, s.label, kind);
        }
    }
    for a in view.actions {
        add(a.group, a.label, ItemKind::Action { key: a.id });
    }

    let grouped = features.iter().any(|(group, _)| group.is_some());
    for (group, item) in features {
        if !grouped {
            items.push(Entry::Item(item));
            continue;
        }
        let name = group.unwrap_or_else(|| "其他".into());
        if let Some(children) = items.iter_mut().find_map(|entry| match entry {
            Entry::Group { label, items, .. } if *label == name => Some(items),
            _ => None,
        }) {
            children.push(item);
        } else {
            let symbol = match item.kind {
                ItemKind::Toggle { .. } => "⚡",
                ItemKind::Bool { .. } | ItemKind::Select { .. } => "🔧",
                ItemKind::Action { .. } => "▶",
                ItemKind::OpenUi | ItemKind::Launch | ItemKind::Stop | ItemKind::Detail => {
                    unreachable!("固定项不参与分组")
                }
            };
            items.push(Entry::Group {
                label: name,
                symbol,
                items: vec![item],
            });
        }
    }
}
