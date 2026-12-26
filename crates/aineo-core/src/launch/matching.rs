use crate::{
    manifest::Source,
    registry::{self, App, Result, invalid, io_error},
    toggle::{Candidate, Host},
};
use std::{
    ffi::OsString,
    io::{self, ErrorKind},
    path::{Path, PathBuf},
};

pub(crate) fn same_path(a: &Path, b: &Path) -> bool {
    #[cfg(windows)]
    if let (Some(a), Some(b)) = (a.to_str(), b.to_str()) {
        return a.to_lowercase() == b.to_lowercase();
    }
    a == b
}

fn script<'a>(
    args: &'a [OsString],
    cwd: Option<&Path>,
) -> io::Result<Option<(PathBuf, &'a [OsString])>> {
    for (index, arg) in args.iter().enumerate() {
        let path = Path::new(arg);
        let path = if path.is_absolute() {
            path.to_owned()
        } else if let Some(cwd) = cwd {
            cwd.join(path)
        } else {
            // 无法排除前面的相对路径就是脚本，不能继续找后面的文件。
            return Ok(None);
        };
        // 普通选项可能不是合法文件名。访问被拒时不能跳过它去匹配后面的文件。
        match path.metadata() {
            Ok(meta) if meta.is_file() => {
                let file = registry::canonicalize(&path)?;
                return Ok(Some((file, &args[index + 1..])));
            }
            Ok(_) => {}
            Err(e)
                if matches!(
                    e.kind(),
                    ErrorKind::NotFound
                        | ErrorKind::NotADirectory
                        | ErrorKind::InvalidFilename
                        | ErrorKind::InvalidInput
                ) => {}
            Err(e) => return Err(e),
        }
    }
    Ok(None)
}

fn bundled(app: &App, cwd: &Path, exe: &Path) -> Result<bool> {
    let local = match &app.manifest.source {
        Source::Local { path } => Some(path.as_path()),
        _ => None,
    };
    for dir in [Some(app.dir.as_path()), Some(cwd), local]
        .into_iter()
        .flatten()
    {
        if dir.try_exists().map_err(io_error(dir))? {
            let root = registry::canonicalize(dir).map_err(io_error(dir))?;
            if exe.ancestors().any(|p| same_path(p, &root)) {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

pub(crate) fn is_option(arg: &str) -> bool {
    arg.starts_with('-') || (cfg!(windows) && arg.starts_with('/'))
}

pub(crate) fn processes(
    app: &App,
    host: &dyn Host,
    exe: &Path,
    args: &[String],
    allow_name: bool,
) -> Result<Vec<Candidate>> {
    let mut candidates = host
        .processes(exe)
        .map_err(|e| invalid(exe, format!("查询软件「{}」进程失败：{e}", app.manifest.id)))?;
    // 开关只在主程序的参数不可读时用运行记录补足身份。可读但不符的参数仍按原规则排除。
    let run = &app.manifest.run;
    let recorded = if allow_name
        && !args.is_empty()
        && args == run.args
        && candidates.iter().any(|p| p.args.is_none())
        && same_path(exe, &super::entry_path(app)?)
        && registry::checked_child(&app.dir.join("logs"))?.is_some()
    {
        super::read_record(&app.dir.join("logs/run.json"))?.filter(|r| r.program == run.program)
    } else {
        None
    };
    let verified = |p: &Candidate| {
        p.args.is_none()
            && recorded
                .as_ref()
                .is_some_and(|r| r.matches(p.pid, p.started_at))
    };
    candidates.retain(|p| p.has_exe || (allow_name && args.is_empty()) || verified(p));
    if candidates.is_empty() || args.is_empty() {
        return Ok(candidates);
    }
    let cwd = app.dir.join(&app.manifest.run.cwd);
    let expected: Vec<OsString> = args.iter().map(Into::into).collect();
    let Some((path, tail)) = script(&expected, Some(&cwd)).map_err(|e| {
        // 参数可能包含凭据，错误只标明软件和程序路径。
        invalid(
            exe,
            format!("无法核对软件「{}」的脚本参数：{e}", app.manifest.id),
        )
    })?
    else {
        // 自带程序只写选项时也认双击启动；模块名、子命令等值必须核对。
        if !args.iter().all(|arg| is_option(arg)) || !bundled(app, &cwd, exe)? {
            candidates.retain(|p| {
                verified(p) || p.args.as_ref().is_some_and(|a| a.starts_with(&expected))
            });
        }
        return Ok(candidates);
    };
    // 其他进程的路径访问不了，只说明认不出它，不能让本软件的状态查询失败。
    candidates.retain(|p| {
        verified(p)
            || p.args.as_ref().is_some_and(|actual| {
                matches!(
                    script(actual, p.cwd.as_deref()),
                    Ok(Some((other, rest))) if same_path(&path, &other) && rest.starts_with(tail)
                )
            })
    });
    Ok(candidates)
}
