//! 接入体检。只读清单、程序路径、配置文件和计划任务状态。
mod suggestions;

use crate::{
    home::Home,
    launch,
    manifest::{Autostart, Control, Kind, Run, Setting},
    registry::{self, App, Result},
    settings,
    toggle::{self, Host, SystemHost},
};
use serde::Serialize;
use std::{ffi::OsStr, io::ErrorKind, path::Path};

#[derive(Debug, Serialize)]
pub struct Report {
    pub id: String,
    pub passed: bool,
    pub findings: Vec<Finding>,
}

#[derive(Debug, Serialize)]
pub struct Finding {
    pub level: Level,
    pub at: String,
    pub problem: String,
    pub fix: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Must,
    Should,
}

pub fn app(home: &Home, id: &str) -> Result<Report> {
    app_with_host(home, &SystemHost, id)
}

pub fn app_with_host(home: &Home, host: &dyn Host, id: &str) -> Result<Report> {
    match registry::info(home, id) {
        Ok(app) => Ok(inspect(&app, host)),
        Err(err @ registry::Error::Missing(_)) => Err(err),
        Err(err) if !crate::id::is_valid_id(id) => Err(err),
        Err(err) => Ok(Report::broken(id, err.to_string())),
    }
}

pub fn all(home: &Home) -> Result<Vec<Report>> {
    all_with_host(home, &SystemHost)
}

pub fn all_with_host(home: &Home, host: &dyn Host) -> Result<Vec<Report>> {
    let scan = registry::scan(home);
    let mut reports: Vec<_> = scan.apps.iter().map(|app| inspect(app, host)).collect();
    reports.extend(
        scan.errors
            .into_iter()
            .map(|e| Report::broken(&e.folder, e.reason)),
    );
    reports.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(reports)
}

impl Report {
    fn broken(id: &str, reason: String) -> Self {
        let mut report = Self::new(id);
        // 反序列化错误可能回显整个参数。只保留位置和要求的类型。
        let problem = if let Some((prefix, detail)) = reason.split_once("清单格式错误：") {
            let (position, message) = detail.split_once('，').unwrap_or(("", detail));
            if message.starts_with("invalid type:") || message.starts_with("invalid value:") {
                let expected = message
                    .rsplit_once(", expected ")
                    .map_or_else(|| "请核对字段类型".into(), |(_, ty)| format!("应为 {ty}"));
                format!("{prefix}清单格式错误：{position}，字段类型不符，{expected}")
            } else {
                reason
            }
        } else {
            reason
        };
        report.must(
            "aineo.toml",
            problem,
            "检查 aineo.toml 的读取权限，按提示修正清单并重新体检",
        );
        report
    }

    fn new(id: &str) -> Self {
        Self {
            id: id.into(),
            passed: true,
            findings: vec![],
        }
    }

    fn should(
        &mut self,
        at: impl Into<String>,
        problem: impl Into<String>,
        fix: impl Into<String>,
    ) {
        self.findings.push(Finding {
            level: Level::Should,
            at: at.into(),
            problem: problem.into(),
            fix: fix.into(),
        });
    }

    fn must(&mut self, at: impl Into<String>, problem: impl Into<String>, fix: impl Into<String>) {
        self.passed = false;
        self.findings.push(Finding {
            level: Level::Must,
            at: at.into(),
            problem: problem.into(),
            fix: fix.into(),
        });
    }
}

fn is_interpreter(exe: &Path) -> bool {
    let name = exe
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase();
    name.starts_with("python")
        || name.starts_with("autohotkey")
        || matches!(
            name.as_str(),
            "py" | "pyw"
                | "node"
                | "deno"
                | "bun"
                | "java"
                | "javaw"
                | "ruby"
                | "perl"
                | "php"
                | "powershell"
                | "pwsh"
                | "cmd"
                | "wscript"
                | "cscript"
                | "mshta"
                | "bash"
                | "dotnet"
        )
}

fn has_script_extension(arg: &str) -> bool {
    const EXTENSIONS: &[&str] = &[
        "py", "pyw", "pyz", "js", "mjs", "cjs", "ts", "jar", "dll", "rb", "pl", "php", "ps1",
        "bat", "cmd", "vbs", "wsf", "hta", "sh", "ahk",
    ];
    Path::new(arg)
        .extension()
        .and_then(OsStr::to_str)
        .is_some_and(|ext| EXTENSIONS.iter().any(|s| ext.eq_ignore_ascii_case(s)))
}

fn inspect(app: &App, host: &dyn Host) -> Report {
    let mut report = Report::new(&app.manifest.id);
    report.programs(app, host);
    report.configs(app);
    report.suggestions(&app.manifest);
    report.findings.sort_by_key(|f| f.level == Level::Should);
    report
}

impl Report {
    fn configs(&mut self, app: &App) {
        for c in &app.manifest.config {
            let at = format!("config.{}", c.id);
            let (path, text) = match settings::config_path(app, c).and_then(|path| {
                let text = settings::read(&path)?;
                Ok((path, text))
            }) {
                Ok(data) => data,
                Err(e) => {
                    self.must(
                        at,
                        format!("无法读取配置文件「{}」：{e}", c.path),
                        "核对 path、文件权限和 UTF-8 编码，避免链接或越界路径",
                    );
                    continue;
                }
            };
            let Some(text) = text else {
                self.should(
                    at,
                    format!("配置文件「{}」还没生成", c.path),
                    "核对 path，若软件首次运行才生成配置，生成后再体检",
                );
                continue;
            };
            // 解析器的错误可能带有配置原文。
            let Ok(doc) = settings::parse(&path, c, Some(&text)) else {
                self.must(
                    at,
                    format!(
                        "配置文件「{}」的 {} 格式错误",
                        c.path,
                        c.format.to_ascii_uppercase()
                    ),
                    "检查清单的 format 是否与文件一致，并修正文件语法",
                );
                continue;
            };
            let mut missing = Vec::new();
            for s in app.manifest.setting.iter().filter(|s| s.config == c.id) {
                let mut suggest_hotkey = false;
                let reason = match doc.lookup(s) {
                    None if s.default.is_some() => continue,
                    None => {
                        missing.push(s.label.as_str());
                        continue;
                    }
                    Some(Ok(value)) if value.is_null() => continue,
                    Some(Ok(value)) => {
                        suggest_hotkey = s.kind == Kind::Text
                            && setting_name_looks_hotkey(s)
                            && value
                                .as_str()
                                .is_some_and(|text| crate::hotkeys::Combo::parse(text).is_ok());
                        settings::problem(s, &value)
                    }
                    Some(Err(reason)) => Some(reason),
                };
                if let Some(reason) = reason {
                    self.must(
                        format!("setting.{}", s.id),
                        format!("「{}」中的设置项「{}」{reason}", c.path, s.label),
                        match s.kind {
                            Kind::Bool if c.format == "ini" => {
                                "核对节名和键名，按文件实际写法设置 true_value 和 false_value"
                            }
                            Kind::Bool => "核对 key 和 type，确保键对应布尔值",
                            Kind::Number => "核对 key、数字类型和 min、max 的取值范围",
                            Kind::Select => "核对 key，在 options 中声明软件支持的选项及其值类型",
                            Kind::Text => "核对 key，确保它指向一个文本值",
                            Kind::Hotkey => {
                                "核对 key 和 hotkey_format，确保配置值符合声明的快捷键写法"
                            }
                        },
                    );
                }
                if suggest_hotkey {
                    self.should(
                        format!("setting.{}", s.id),
                        format!("文本设置项「{}」的值像按键组合", s.label),
                        format!(
                            "如果「{}」是全局快捷键，把 type = \"text\" 改为 type = \"hotkey\"，必要时填写 hotkey_format 或 enabled_by",
                            s.id
                        ),
                    );
                }
            }
            if !missing.is_empty() {
                self.should(
                    at,
                    format!(
                        "配置文件「{}」中找不到设置项：{}",
                        c.path,
                        missing.join("、")
                    ),
                    "核对这些设置项的 key 路径，若软件按需写入，保存设置后再体检",
                );
            }
        }
    }

    fn script(&mut self, at: &str, cwd: &Path, exe: &Path, args: &[String]) {
        if !is_interpreter(exe) {
            return;
        }
        let field = if at == "run.args" {
            "args"
        } else {
            "process_args"
        };
        let mut values = args
            .iter()
            .filter(|arg| !launch::matching::is_option(arg))
            .peekable();
        if values.peek().is_none() {
            self.must(
                at,
                format!(
                    "共用程序「{}」没有明确的脚本，停止时可能误停其他软件",
                    exe.display()
                ),
                format!("在 {field} 中单独写出脚本路径，或 -m 加模块名"),
            );
        } else if let Some(script) = values.find(|arg| has_script_extension(arg)) {
            // 参数可能含凭据，只报告清单位置和原因。
            let fix = format!("核对 {field} 中的脚本路径，相对路径从 cwd 起算");
            match cwd.join(script).metadata() {
                Ok(meta) if meta.is_file() => {}
                Ok(_) => self.must(at, "参数里的脚本路径不是普通文件", fix),
                Err(e) if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => {
                    self.must(at, "参数里的脚本文件不存在", fix);
                }
                Err(e) => self.must(at, format!("无法核对参数里的脚本文件：{e}"), fix),
            }
        }
    }

    fn no_entry(&mut self, run: &Run) {
        self.must(
            "run.program",
            format!("找不到入口程序「{}」", run.program),
            "核对 program 相对于 cwd 的路径，或填写 PATH 中的程序名",
        );
    }

    fn programs(&mut self, app: &App, host: &dyn Host) {
        let run = &app.manifest.run;
        let cwd = app.dir.join(&run.cwd);
        if !cwd.is_dir() {
            self.must(
                "run.cwd",
                format!(
                    "工作目录「{}」不存在、无法访问或不是文件夹",
                    run.cwd.display()
                ),
                "把 cwd 改为入口程序使用的现有文件夹",
            );
            // 相对路径都从工作目录算起，只有绝对路径的入口还能核对。
            let program = Path::new(&run.program);
            if program.is_absolute() && !program.is_file() {
                self.no_entry(run);
            }
            return;
        }
        let mut entry = None;
        match launch::find_program(&self.id, &cwd, run) {
            Ok(Some(path)) if path.is_file() => match registry::canonicalize(&path) {
                Ok(exe) => {
                    self.script("run.args", &cwd, &exe, &run.args);
                    entry = Some(exe);
                }
                Err(e) => self.must(
                    "run.program",
                    format!("无法访问入口程序「{}」：{e}", run.program),
                    "核对入口程序路径和访问权限",
                ),
            },
            Ok(_) => self.no_entry(run),
            Err(e) => self.must("run.program", e.to_string(), "核对入口程序路径和访问权限"),
        }
        for action in &app.manifest.action {
            let Some(name) = &action.program else {
                continue;
            };
            let at = format!("action.{}", action.id);
            let result = settings::expand(&app.dir, name).and_then(|program| {
                let target = Run {
                    program,
                    cwd: run.cwd.clone(),
                    args: vec![],
                };
                launch::find_program(&self.id, &cwd, &target)
            });
            match result {
                Ok(Some(path)) if path.is_file() => {}
                Ok(_) => self.must(
                    at,
                    format!("找不到操作「{}」的程序「{name}」", action.label),
                    "核对操作的 program 路径，使用入口时可省略 program",
                ),
                Err(e) => self.must(at, e.to_string(), "核对操作程序的路径变量和访问权限"),
            }
        }
        for t in &app.manifest.toggle {
            let at = format!("toggle.{}", t.id);
            if t.controls.contains(&Control::Process)
                && let Some(name) = &t.process
            {
                match toggle::process_spec(app, t) {
                    Ok((path, args)) if path.is_file() => {
                        let same = entry
                            .as_ref()
                            .is_some_and(|exe| launch::matching::same_path(exe, &path))
                            && args == run.args;
                        if !same {
                            self.script(&at, &cwd, &path, &args);
                        }
                    }
                    Ok(_) => self.must(
                        &at,
                        format!("找不到开关「{}」的程序「{name}」", t.label),
                        "把 process 改为实际进程的程序路径",
                    ),
                    Err(e) => self.must(
                        &at,
                        format!("无法核对程序「{name}」：{e}"),
                        "核对 process 路径和参数中的路径变量",
                    ),
                }
            }
            let name = match &t.autostart {
                Some(Autostart::Schtask(name)) => name.clone(),
                Some(Autostart::Aineo(id)) => format!(r"\aineo\{id}"),
                _ => continue,
            };
            if let Err(e) = host.enabled(&Autostart::Schtask(name.clone())) {
                // PowerShell 的报错从第二行起是脚本位置，对改清单没有用。
                let reason = e.to_string();
                let reason = reason.lines().next().unwrap_or_default();
                self.must(
                    at,
                    format!("无法查询计划任务「{name}」：{reason}"),
                    "核对 autostart 指向的计划任务名和访问权限",
                );
            }
        }
    }
}

fn setting_name_looks_hotkey(s: &Setting) -> bool {
    [&s.id, &s.key, &s.label].iter().any(|name| {
        let normalized = name.to_ascii_lowercase();
        ["hotkey", "快捷键", "热键", "shortcut"]
            .iter()
            .any(|word| normalized.contains(word))
    })
}

#[cfg(test)]
mod tests;
