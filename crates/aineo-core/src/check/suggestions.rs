use super::Report;
use crate::manifest::Manifest;

impl Report {
    pub(super) fn suggestions(&mut self, m: &Manifest) {
        if m.description.trim().is_empty() {
            self.should(
                "description",
                "没写简介",
                "在清单顶层用 description 简述软件用途",
            );
        }
        if m.category.as_deref().is_none_or(|c| c.trim().is_empty()) {
            self.should(
                "category",
                "没写主分类",
                "运行 aineo categories 查看名单，在清单顶层填写 category",
            );
        }
        if m.ui.is_none() {
            let origin = m
                .run
                .args
                .iter()
                .chain(m.action.iter().flat_map(|a| &a.args))
                .find_map(|arg| local_origin(arg));
            let opens = m.action.iter().any(|a| {
                a.label.contains("打开")
                    && ["界面", "页面", "网页", "后台", "面板", "控制台"]
                        .iter()
                        .any(|word| a.label.contains(word))
            });
            if let Some(url) = origin {
                self.should(
                    "ui",
                    "参数里有本机网址，没写界面地址",
                    format!("确认是管理界面后，在 [ui] 中填写 url = \"{url}\""),
                );
            } else if opens {
                self.should(
                    "ui",
                    "有打开界面的操作，没写界面地址",
                    "如果是网页界面，在 [ui] 中填写不含凭据的 url",
                );
            }
        }
        for (i, a) in m.action.iter().enumerate() {
            for b in &m.action[i + 1..] {
                if opposites(&a.label, &b.label) || opposites(&b.label, &a.label) {
                    self.should(
                        format!("action.{}", a.id),
                        format!("「{}」和「{}」是一对相反操作", a.label, b.label),
                        "能从配置或进程读取状态时，合并成一个 [[toggle]] 开关",
                    );
                }
            }
        }
        for s in &m.setting {
            if s.kind == crate::manifest::Kind::Text
                && [&s.id, &s.key, &s.label]
                    .iter()
                    .any(|name| credential(name))
            {
                self.should(
                    format!("setting.{}", s.id),
                    format!("文本设置项「{}」可能包含凭据", s.label),
                    "核对用途，若是凭据就移除该设置项声明，避免在详情和命令行展示",
                );
            }
        }
        let count = m.setting.iter().filter(|s| s.group.is_none()).count();
        if count > 8 {
            self.should(
                "setting",
                format!("{count} 个设置项没分组"),
                "按用途为相关设置项填写相同的 group",
            );
        }
    }
}

fn local_origin(arg: &str) -> Option<String> {
    // 兼容 --url=...，只从解析后的字段重建网址，不回显 userinfo、路径和查询串。
    let start = arg.find("://")?;
    let scheme = arg[..start]
        .rsplit(|c: char| !c.is_ascii_alphabetic())
        .next()?;
    let uri = arg[start - scheme.len()..]
        .parse::<ureq::http::Uri>()
        .ok()?;
    let scheme = uri.scheme_str()?;
    let host = uri.host()?;
    if !matches!(scheme, "http" | "https")
        || !(host.eq_ignore_ascii_case("localhost")
            || host
                .trim_matches(['[', ']'])
                .parse::<std::net::IpAddr>()
                .is_ok_and(|ip| ip.is_loopback()))
    {
        return None;
    }
    let port = uri.port_u16().map(|p| format!(":{p}")).unwrap_or_default();
    Some(format!("{scheme}://{host}{port}"))
}

fn opposites(a: &str, b: &str) -> bool {
    [
        ("开始", "暂停"),
        ("恢复", "暂停"),
        ("开始", "停止"),
        ("启动", "停止"),
        ("启用", "停用"),
        ("启用", "禁用"),
        ("启用", "暂停"),
        ("开启", "关闭"),
        ("打开", "关闭"),
        ("显示", "隐藏"),
    ]
    .iter()
    .any(|&(from, to)| {
        a.match_indices(from).any(|(i, _)| {
            b.strip_prefix(&a[..i])
                .and_then(|rest| rest.strip_prefix(to))
                == Some(&a[i + from.len()..])
        })
    })
}

fn credential(name: &str) -> bool {
    let normalized: String = name
        .chars()
        .filter(|c| c.is_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect();
    [
        "apikey",
        "token",
        "secret",
        "password",
        "passwd",
        "cookie",
        "credential",
        "密钥",
        "密码",
        "令牌",
        "口令",
        "凭据",
    ]
    .iter()
    .any(|word| normalized.contains(word))
}
