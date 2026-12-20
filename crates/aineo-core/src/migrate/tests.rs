use super::*;
use crate::tray::tests::Icons;
use crate::{registry::RegisterOptions, toggle::tests::Fake};
use std::collections::BTreeMap;

pub(crate) fn teardown_with_tray(
    home: &Home,
    restore: bool,
    icons: &dyn crate::tray::Host,
) -> Result<Option<PathBuf>> {
    super::teardown_with(home, restore, &mut Machine::new(), icons)
}

struct Machine {
    _tmp: tempfile::TempDir,
    home: Home,
    from: PathBuf,
    dir: PathBuf,
    survey: Survey,
    processes: Fake,
    tasks: BTreeMap<String, String>,
    links: BTreeMap<PathBuf, PathBuf>,
    keys: BTreeMap<String, String>,
    com: Vec<(PathBuf, bool)>,
    denied: bool,
    protected: bool,
    administrator: bool,
    single_consent: bool,
    on_consent: Option<fn(&Machine)>,
    deny_create: bool,
}

#[test]
fn 远程不能提权() {
    // 场景：需要管理员权限，远程迁移及还原均拒绝并保留原状态
    let mut m = Machine::new();
    m.component();
    let home = m.home.clone();
    assert!(
        run_with(&home, "x", &mut m, false)
            .unwrap_err()
            .to_string()
            .contains("本人")
    );
    assert!(!m.dir.join("app").exists());
    m.migrate().unwrap();
    assert!(restore_with(&home, "x", &mut m, false).is_err());
    assert!(m.dir.join("migration.json").is_file());
}

#[test]
fn 删除前检查外部启动的原件() {
    // 场景：迁移后从旧位置启动，拒绝删除该文件夹
    let mut m = Machine::new();
    m.migrate().unwrap();
    m.processes = Fake::running_at(m.from.join("x.exe"));
    assert!(m.delete().is_err());
    assert!(m.from.join("x.exe").exists());
}

#[test]
fn 旧配置同大小改动也不删除() {
    // 场景：预演后在原位置编辑配置，删除不能丢失修改
    let mut m = Machine::new();
    m.migrate().unwrap();
    fs::write(m.from.join("cfg/data.json"), "[]").unwrap();
    assert!(m.delete().is_err());
    assert_eq!(
        fs::read_to_string(m.from.join("cfg/data.json")).unwrap(),
        "[]"
    );
}

#[test]
fn 拒绝越界登记和篡改的记录() {
    // 场景：DLL 越界或记录被改成其他位置，不能迁移或删除
    let mut m = Machine::new();
    let before = m.manifest();
    m.edit("[[com]]\ndll='../outside.dll'");
    assert!(m.migrate().is_err());
    fs::write(m.dir.join("aineo.toml"), before).unwrap();
    m.migrate().unwrap();
    let file = m.dir.join("migration.json");
    let mut record: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
    record["from"] = serde_json::json!(m.home.root);
    fs::write(file, record.to_string()).unwrap();
    assert!(m.delete().is_err());
    assert!(m.restore().is_err());
    assert!(m.from.join("x.exe").exists());
}

#[test]
fn 软件内绝对入口和配置一起迁移() {
    // 场景：清单用绝对路径表示程序和配置，迁移时同步切换，原样还原
    let mut m = Machine::new();
    let mut table: toml::Table = toml::from_str(&m.manifest()).unwrap();
    table["run"]["program"] = m.from.join("x.exe").to_string_lossy().into_owned().into();
    fs::write(m.dir.join("aineo.toml"), toml::to_string(&table).unwrap()).unwrap();
    m.edit(&format!(
        "[[config]]\nid='data'\npath='{}'",
        m.from.join("cfg/data.json").display()
    ));
    let original = m.manifest();
    m.migrate().unwrap();
    let app = registry::info(&m.home, "x").unwrap();
    assert_eq!(
        Path::new(&app.manifest.run.program),
        m.dir.join("app/x.exe")
    );
    assert_eq!(
        Path::new(&app.manifest.config[0].path),
        m.dir.join("app/cfg/data.json")
    );
    m.restore().unwrap();
    assert_eq!(m.manifest(), original);
}

#[test]
fn 迁移中禁止并发操作() {
    // 场景：另一个进程持有迁移锁，拒绝迁移且不创建副本
    let mut m = Machine::new();
    let lock = fs::File::create_new(m.dir.join("migration.lock")).unwrap();
    lock.try_lock().unwrap();
    assert!(m.migrate().is_err());
    assert!(!m.dir.join("app").exists());
}

#[test]
fn 卸载还原单个失败不影响其他软件() {
    // 场景：一份记录损坏，仍还原其他软件并在桌面报告失败
    let mut m = Machine::new();
    m.migrate().unwrap();
    let bad = m.home.apps_dir().join("bad");
    fs::create_dir(&bad).unwrap();
    fs::write(bad.join("aineo.toml"), "[").unwrap();
    assert!(teardown_with(&m.home.clone(), true, &mut m, &Icons::default()).is_err());
    assert!(!m.dir.join("app").exists());
    let note = fs::read_to_string(m.home.root.join("aineo 还原说明.md")).unwrap();
    assert!(note.contains("bad") && note.contains("测试 old"));
}
impl Machine {
    fn new() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let root = registry::canonicalize(tmp.path()).unwrap();
        let home = Home::new(root.join("home"));
        let from = root.join("测试 old");
        fs::create_dir_all(from.join("cfg")).unwrap();
        fs::write(from.join("cfg/data.json"), "{}").unwrap();
        fs::write(from.join("x.exe"), "x").unwrap();
        let dir = registry::register(
            &home,
            &from,
            RegisterOptions {
                id: Some("x".into()),
                ..Default::default()
            },
        )
        .unwrap()
        .dir;
        Self {
            _tmp: tmp,
            home,
            from,
            dir,
            survey: Survey::default(),
            processes: Fake::new(false, false),
            tasks: BTreeMap::new(),
            links: BTreeMap::new(),
            keys: BTreeMap::new(),
            com: vec![],
            denied: false,
            protected: false,
            administrator: false,
            single_consent: false,
            on_consent: None,
            deny_create: false,
        }
    }
    fn manifest(&self) -> String {
        fs::read_to_string(self.dir.join("aineo.toml")).unwrap()
    }
    fn edit(&self, extra: &str) {
        fs::write(
            self.dir.join("aineo.toml"),
            format!("{}\n{}", self.manifest(), extra),
        )
        .unwrap();
    }
    fn task(&mut self) {
        self.edit(
            r#"[[toggle]]
id='boot'
label='自启'
controls=['autostart']
autostart={schtask='\Old'}"#,
        );
        self.tasks.insert(r"\Old".into(), "原 XML".into());
        self.survey.tasks.push(Task {
            old_name: r"\Old".into(),
            old_xml: "原 XML".into(),
            new_name: r"\aineo\x".into(),
            admin: true,
            enabled: Some(true),
            reused: false,
        });
    }
    fn link(&mut self, name: &str, public: bool) {
        let path = self.home.root.join(name);
        let target = self.from.join("x.exe");
        self.links.insert(path.clone(), target.clone());
        self.survey.shortcuts.push(Shortcut {
            path,
            target,
            workdir: self.from.clone(),
            args: "-a".into(),
            public,
        });
    }
    fn component(&self) {
        fs::write(self.from.join("cam.dll"), "dll").unwrap();
        self.edit("[[com]]\ndll='cam.dll'");
    }
    fn migrate(&mut self) -> Result<MigrationPlan> {
        run_with(&self.home.clone(), "x", self, true)
    }
    fn restore(&mut self) -> Result<()> {
        restore_with(&self.home.clone(), "x", self, true).map(|_| ())
    }
    fn delete(&mut self) -> Result<()> {
        remove_with(&self.home.clone(), "x", self)
    }
}
impl Host for Machine {
    fn protected(&self, path: &Path) -> bool {
        self.protected && self.from == path
    }
    fn processes(&self) -> &dyn crate::toggle::Host {
        &self.processes
    }
    fn survey(&self, _: &Path, _: &str) -> Result<Survey> {
        Ok(self.survey.clone())
    }
    fn export(&self, name: &str, _: &str) -> Result<Task> {
        self.survey
            .tasks
            .iter()
            .find(|t| t.old_name == name)
            .cloned()
            .ok_or_else(|| invalid(&self.dir, "没有任务"))
    }
    fn desktop(&self) -> Result<PathBuf> {
        Ok(self.home.root.clone())
    }
    fn elevate(&mut self, r: &Record, mode: Mode) -> Result<()> {
        if self.denied {
            return Err(invalid(&self.dir, "用户拒绝提权"));
        }
        self.denied = self.single_consent;
        if let Some(change) = self.on_consent.take() {
            change(self);
        }
        let app = registry::info(&self.home, &r.id)?;
        self.administrator = true;
        let result = admin_steps(self, &app, r, mode);
        self.administrator = false;
        result
    }
    fn copy(&self, from: &Path, to: &Path) -> Result<String> {
        if (self.protected || self.deny_create) && to == self.from && !self.administrator {
            return Err(io_error(to)(std::io::ErrorKind::PermissionDenied.into()));
        }
        copy_verified(from, to)
    }
    fn apply(&mut self, step: &Step) -> Result<()> {
        match step {
            Step::Link { link: s, .. } => {
                if s.path.ends_with("bad.lnk") || !self.links.contains_key(&s.path) {
                    return Err(invalid(&s.path, "无法改写"));
                }
                self.links.insert(s.path.clone(), s.target.clone());
            }
            Step::Key { name, value, .. } => {
                self.keys.insert(name.clone(), value.clone());
            }
            Step::Create {
                task,
                forward,
                action,
                ..
            } => {
                if *forward {
                    let xml = if let Some(action) = action {
                        assert_eq!(action.exe, self.home.root.join("aineo.exe"));
                        format!("aineo.exe {}", action.args)
                    } else {
                        "新 XML".into()
                    };
                    self.tasks.insert(task.new_name.clone(), xml);
                } else {
                    self.tasks
                        .insert(task.old_name.clone(), task.old_xml.clone());
                }
            }
            Step::Delete { name, .. } => {
                self.tasks.remove(name);
            }
            Step::Com { path, register } => self.com.push((path.clone(), *register)),
        }
        Ok(())
    }
}
#[test]
fn 迁移复制并改清单() {
    // 场景：原地登记软件迁移，复制本体和配置并保留原件
    let mut m = Machine::new();
    m.migrate().unwrap();
    let app = registry::info(&m.home, "x").unwrap();
    assert_eq!(app.manifest.source, Source::Copy);
    assert_eq!(app.manifest.run.cwd, Path::new("app"));
    assert_eq!(app.manifest.migrated_from.as_ref(), Some(&m.from));
    assert_eq!(
        fs::read_to_string(m.dir.join("app/cfg/data.json")).unwrap(),
        "{}"
    );
    assert!(m.from.join("x.exe").is_file());
    let record: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(m.dir.join("migration.json")).unwrap()).unwrap();
    assert_eq!(record["old_removed"], false);
    assert_eq!(record["version"], 1);
    assert!(registry::uninstall(&m.home, "x", true).is_err());
    assert!(m.dir.join("migration.json").is_file());
}
#[test]
fn 确认后删除旧文件夹() {
    // 场景：仅迁移后能删除原件，删除后还原会复制回去
    let mut m = Machine::new();
    assert!(m.delete().is_err());
    m.migrate().unwrap();
    m.delete().unwrap();
    assert!(!m.from.exists());
    m.restore().unwrap();
    assert_eq!(
        fs::read_to_string(m.from.join("cfg/data.json")).unwrap(),
        "{}"
    );
    assert!(!m.dir.join("app").exists());
    assert!(!m.dir.join("migration.json").exists());
}
#[test]
fn 中途失败整体回滚() {
    // 场景：第二个快捷方式不可写，撤销前一个和清单并移除副本
    let mut m = Machine::new();
    m.link("a.lnk", false);
    m.link("bad.lnk", false);
    let old = m.manifest();
    let links = m.links.clone();
    assert!(m.migrate().unwrap_err().to_string().contains("bad.lnk"));
    assert_eq!(m.manifest(), old);
    assert_eq!(m.links, links);
    assert!(!m.dir.join("app").exists());
    assert!(m.from.join("x.exe").exists());
}
#[test]
fn 接管计划任务自启() {
    // 场景：最高权限计划任务，迁移后仅保留新任务并切换开关
    let mut m = Machine::new();
    m.task();
    assert!(m.migrate().unwrap().needs_admin);
    assert_eq!(m.tasks.keys().collect::<Vec<_>>(), [r"\aineo\x"]);
    let app = registry::info(&m.home, "x").unwrap();
    assert!(
        matches!(&app.manifest.toggle[0].autostart,Some(crate::manifest::Autostart::Schtask(n)) if n==r"\aineo\x")
    );
}
#[test]
fn 还原迁移恢复旧计划任务() {
    // 场景：按记录还原任务 XML、开关和清单
    let mut m = Machine::new();
    m.task();
    let before = m.manifest();
    m.migrate().unwrap();
    m.restore().unwrap();
    assert_eq!(m.tasks, BTreeMap::from([(r"\Old".into(), "原 XML".into())]));
    assert_eq!(m.manifest(), before);
}
#[test]
fn 改写快捷方式并可还原() {
    // 场景：快捷方式和 Run 值指向旧目录，迁移与还原都保留参数
    let mut m = Machine::new();
    m.link("a.lnk", false);
    let old = format!("\"{}\" -q", m.from.join("x.exe").display());
    m.survey.run_keys.push(RunKey {
        name: "boot".into(),
        old: old.clone(),
        kind: "REG_SZ".into(),
    });
    assert!(!m.migrate().unwrap().needs_admin);
    assert_eq!(m.links[&m.home.root.join("a.lnk")], m.dir.join("app/x.exe"));
    assert_eq!(
        m.keys["boot"],
        format!("\"{}\" -q", m.dir.join("app").join("x.exe").display())
    );
    m.restore().unwrap();
    assert_eq!(m.links[&m.home.root.join("a.lnk")], m.from.join("x.exe"));
    assert_eq!(m.keys["boot"], old);
}
#[test]
fn 系统登记换到新位置() {
    // 场景：清单声明 DLL，管理员先注销旧位置再登记新位置
    let mut m = Machine::new();
    m.component();
    assert!(m.migrate().unwrap().needs_admin);
    assert_eq!(
        m.com,
        [
            (m.from.join("cam.dll"), false),
            (m.dir.join("app/cam.dll"), true)
        ]
    );
}
#[test]
fn 拒绝提权时回滚() {
    // 场景：公共快捷方式和组件需要提权，拒绝后还原用户快捷方式和清单
    let mut m = Machine::new();
    m.link("a.lnk", false);
    m.link("b.lnk", true);
    m.component();
    let before = m.manifest();
    let links = m.links.clone();
    m.denied = true;
    assert!(m.migrate().unwrap_err().to_string().contains("拒绝"));
    assert_eq!(m.manifest(), before);
    assert_eq!(m.links, links);
    assert!(m.com.is_empty());
    assert!(!m.dir.join("app").exists());
}
#[test]
fn 安装版不能迁移() {
    // 场景：卸载列表命中或清单禁止迁移，预演给原因，执行被拒绝
    let mut m = Machine::new();
    m.survey.installed = true;
    assert_eq!(
        plan_with(&m.home, "x", &m).unwrap().reason.as_deref(),
        Some("安装版软件不建议迁移")
    );
    assert!(m.migrate().is_err());
    m.survey.installed = false;
    fs::write(
        m.dir.join("aineo.toml"),
        format!("migrate=false\n{}", m.manifest()),
    )
    .unwrap();
    assert!(m.migrate().unwrap_err().to_string().contains("禁止"));
}
#[test]
fn 运行中不能迁移() {
    // 场景：外部启动的软件仍在运行，提示先关闭
    let mut m = Machine::new();
    m.processes = Fake::running_at(m.from.join("x.exe"));
    assert!(m.migrate().unwrap_err().to_string().contains("先关闭"));
}
#[test]
fn 卸载还原全部并写说明() {
    // 场景：逐个还原两个软件，说明列出位置、任务、组件和快捷方式
    let mut m = Machine::new();
    let other = m.from.with_file_name("other");
    fs::create_dir(&other).unwrap();
    fs::write(other.join("y.exe"), "y").unwrap();
    registry::register(
        &m.home,
        &other,
        RegisterOptions {
            id: Some("y".into()),
            ..Default::default()
        },
    )
    .unwrap();
    run_with(&m.home.clone(), "y", &mut m, true).unwrap();
    m.task();
    m.link("a.lnk", true);
    m.component();
    m.migrate().unwrap();
    teardown_with(&m.home.clone(), true, &mut m, &Icons::default()).unwrap();
    let note = fs::read_to_string(m.home.root.join("aineo 还原说明.md")).unwrap();
    for word in ["测试 old", "other", "a.lnk", r"\Old", "cam.dll"] {
        assert!(note.contains(word), "{note}");
    }
    assert!(!m.dir.join("app").exists());
    assert!(!m.home.apps_dir().join("y/app").exists());
    assert_eq!(m.tasks[r"\Old"], "原 XML");
}
#[test]
fn 卸载保留不动软件() {
    // 场景：选择保留，迁移记录与副本保持不变
    let mut m = Machine::new();
    m.migrate().unwrap();
    teardown_with(&m.home.clone(), false, &mut m, &Icons::default()).unwrap();
    assert!(m.dir.join("app/x.exe").exists());
    assert!(m.dir.join("migration.json").exists());
}

#[test]
fn 再次卸载保留上次还原说明() {
    // 场景：重复执行卸载还原，桌面上一次的放回位置应仍可查询
    let mut m = Machine::new();
    m.migrate().unwrap();
    let home = m.home.clone();
    teardown_with(&home, true, &mut m, &Icons::default()).unwrap();
    teardown_with(&home, true, &mut m, &Icons::default()).unwrap();
    assert!(
        fs::read_to_string(home.root.join("aineo 还原说明.md"))
            .unwrap()
            .contains("测试 old")
    );
}

#[test]
fn 还原失败保留副本并撤销复制() {
    // 场景：旧目录已删，还原时拒绝提权，回到完整可重试的迁移状态
    let mut m = Machine::new();
    m.task();
    m.migrate().unwrap();
    m.delete().unwrap();
    let before = m.manifest();
    m.denied = true;
    assert!(m.restore().is_err());
    assert_eq!(m.manifest(), before);
    assert!(m.dir.join("app/x.exe").is_file());
    assert!(m.dir.join("migration.json").is_file());
    assert!(!m.from.exists());
    m.denied = false;
    m.restore().unwrap();
    assert_eq!(m.tasks[r"\Old"], "原 XML");
}

#[test]
fn 还原到需管理员的原目录合并为一次提权() {
    // 场景：原件已删，用户只允许一次提权，同时恢复最新配置、公共快捷方式、最高权限任务和系统登记
    let mut m = Machine::new();
    m.protected = true;
    m.task();
    m.link("public.lnk", true);
    m.component();
    let original = m.manifest();
    m.migrate().unwrap();
    m.delete().unwrap();
    fs::write(m.dir.join("app/cfg/data.json"), "[]").unwrap();
    m.single_consent = true;
    m.restore().unwrap();
    assert_eq!(
        fs::read_to_string(m.from.join("cfg/data.json")).unwrap(),
        "[]"
    );
    assert_eq!(m.manifest(), original);
    assert_eq!(m.tasks, BTreeMap::from([(r"\Old".into(), "原 XML".into())]));
    assert_eq!(
        m.links[&m.home.root.join("public.lnk")],
        m.from.join("x.exe")
    );
    assert_eq!(m.com.last(), Some(&(m.from.join("cam.dll"), true)));
    assert!(!m.dir.join("app").exists());
    assert!(!m.dir.join("migration.json").exists());
}

#[test]
fn 仅还原目录需要管理员也要预告并禁止远程执行() {
    // 场景：原目录受保护且没有系统集成，预演告知需要提权，远程拒绝，本人可还原
    let mut m = Machine::new();
    m.protected = true;
    assert!(!m.migrate().unwrap().needs_admin);
    m.delete().unwrap();
    let home = m.home.clone();
    assert!(plan_with(&home, "x", &m).unwrap().needs_admin);
    assert!(
        restore_with(&home, "x", &mut m, false)
            .err()
            .unwrap()
            .to_string()
            .contains("本人")
    );
    assert!(!m.from.exists());
    m.restore().unwrap();
    assert!(m.from.join("x.exe").is_file());
}

#[test]
fn 提权还原不覆盖重新出现的目录() {
    // 场景：原件删除后同名目录已重新创建，拒绝复制并完整保留两边
    let mut m = Machine::new();
    m.protected = true;
    m.migrate().unwrap();
    m.delete().unwrap();
    fs::create_dir(&m.from).unwrap();
    fs::write(m.from.join("private.txt"), "保留").unwrap();
    assert!(m.restore().is_err());
    assert_eq!(
        fs::read_to_string(m.from.join("private.txt")).unwrap(),
        "保留"
    );
    assert!(!m.from.join("x.exe").exists());
    assert!(m.dir.join("app/x.exe").is_file());
    assert!(m.dir.join("migration.json").is_file());
}

#[test]
fn 提权等待期间更换复制路径会拒绝还原() {
    // 场景：等待用户确认时迁移记录被换成其他来源或目标，管理员拒绝复制
    fn redirect(m: &Machine, key: &str) {
        let path = m.dir.join("migration.json");
        let mut record: serde_json::Value =
            serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        record[key] = serde_json::json!(m.from.with_file_name("other"));
        fs::write(path, serde_json::to_vec_pretty(&record).unwrap()).unwrap();
    }
    let changes: [fn(&Machine); 2] = [|m| redirect(m, "from"), |m| redirect(m, "to")];
    for change in changes {
        let mut m = Machine::new();
        m.protected = true;
        m.migrate().unwrap();
        m.delete().unwrap();
        m.on_consent = Some(change);
        assert!(m.restore().unwrap_err().to_string().contains("迁移记录"));
        assert!(!m.from.exists());
        assert!(!m.from.with_file_name("other").exists());
        assert!(m.dir.join("app/x.exe").is_file());
    }
}

#[test]
fn 受保护目录还原中途失败可重试() {
    // 场景：复制后公共快捷方式丢失，回滚任务和复制，修复快捷方式后能再次还原
    let mut m = Machine::new();
    m.protected = true;
    m.task();
    m.link("public.lnk", true);
    m.link("user.lnk", false);
    m.migrate().unwrap();
    m.delete().unwrap();
    let link = m.home.root.join("public.lnk");
    let target = m.links.remove(&link).unwrap();
    m.single_consent = true;
    assert!(m.restore().unwrap_err().to_string().contains("public.lnk"));
    assert!(!m.from.exists());
    assert_eq!(m.tasks.keys().collect::<Vec<_>>(), [r"\aineo\x"]);
    assert_eq!(
        m.links[&m.home.root.join("user.lnk")],
        m.dir.join("app/x.exe")
    );
    assert!(m.dir.join("migration.json").is_file());
    m.links.insert(link, target);
    m.denied = false;
    m.restore().unwrap();
    assert!(m.from.join("x.exe").is_file());
}

#[test]
fn 普通目录创建被拒时也能合并提权() {
    // 场景：非标准保护目录创建被拒，用户拒绝时保留副本，同意后一次恢复目录与任务
    let mut m = Machine::new();
    m.task();
    m.migrate().unwrap();
    m.delete().unwrap();
    m.deny_create = true;
    m.denied = true;
    assert!(m.restore().unwrap_err().to_string().contains("拒绝提权"));
    assert!(!m.from.exists());
    assert!(m.dir.join("app/x.exe").is_file());
    m.denied = false;
    m.single_consent = true;
    m.restore().unwrap();
    assert_eq!(m.tasks[r"\Old"], "原 XML");
    assert!(m.from.join("x.exe").is_file());
}

#[test]
fn 提权还原前检查清单能否写入() {
    // 场景：清单临时文件被占用，不能先写回受保护目录导致后续无法重试
    let mut m = Machine::new();
    m.protected = true;
    m.migrate().unwrap();
    m.delete().unwrap();
    let tmp = m.dir.join("aineo.migration.tmp");
    fs::write(&tmp, "已占用").unwrap();
    assert!(m.restore().is_err());
    assert!(!m.from.exists());
    assert_eq!(fs::read_to_string(&tmp).unwrap(), "已占用");
    assert!(m.dir.join("migration.json").is_file());
    assert!(m.dir.join("app/x.exe").is_file());
    fs::remove_file(tmp).unwrap();
    m.restore().unwrap();
    assert!(m.from.join("x.exe").is_file());
}

pub(crate) fn check_takeover() {
    for denied in [true, false] {
        let mut m = Machine::new();
        m.task();
        m.single_consent = true;
        m.denied = denied;
        let before = m.manifest();
        let flag = m.dir.join("autostart.json");
        let result = takeover_with(&m.home.clone(), "x", Some("boot"), &mut m);
        if denied {
            assert!(result.unwrap_err().to_string().contains("拒绝"));
            assert_eq!(m.manifest(), before);
            assert!(!flag.exists());
            assert_eq!(m.tasks, BTreeMap::from([(r"\Old".into(), "原 XML".into())]));
        } else {
            result.unwrap();
            assert!(m.denied);
            assert_eq!(
                m.tasks,
                BTreeMap::from([(r"\aineo\x".into(), "aineo.exe autostart x".into())])
            );
            assert!(read(&flag).unwrap().contains("原 XML"));
            let app = registry::info(&m.home, "x").unwrap();
            assert!(
                matches!(&app.manifest.toggle[0].autostart,Some(crate::manifest::Autostart::Aineo(id)) if id=="x")
            );
        }
    }
}
#[test]
fn 还原接管的自启() {
    // 场景：接管后迁移再还原或直接卸载还原，均恢复原 XML 并删除新任务（issue #008）
    for moved in [true, false] {
        let mut m = Machine::new();
        m.task();
        let before = m.manifest();
        let home = m.home.clone();
        takeover_with(&home, "x", None, &mut m).unwrap();
        m.survey.tasks.clear();
        m.processes.set_task_enabled(true);
        if moved {
            m.denied = true;
            m.migrate().unwrap();
            m.denied = false;
            m.restore().unwrap();
        } else {
            teardown_with(&home, true, &mut m, &Icons::default()).unwrap();
        }
        assert_eq!(m.manifest(), before);
        assert_eq!(m.tasks, BTreeMap::from([(r"\Old".into(), "原 XML".into())]));
        assert!(!m.dir.join("autostart.json").exists());
    }
}

#[test]
fn 授权期间修改清单则取消接管() {
    // 场景：等待用户确认期间更改清单，拒绝接管，保留修改和旧任务（issue #008）
    let mut m = Machine::new();
    m.task();
    m.on_consent = Some(|m| m.edit("# 用户修改"));
    assert!(takeover_with(&m.home.clone(), "x", None, &mut m).is_err());
    assert!(m.manifest().contains("# 用户修改"));
    assert_eq!(m.tasks, BTreeMap::from([(r"\Old".into(), "原 XML".into())]));
    assert!(!m.dir.join("autostart.json").exists());
}

#[test]
fn 迁移保留原自启关闭状态() {
    // 场景：迁移停用的计划任务，入口改用隐藏命令，开关仍关闭，恢复后移除标记（issue #008）
    let mut m = Machine::new();
    m.task();
    m.survey.tasks[0].enabled = Some(false);
    m.migrate().unwrap();
    assert_eq!(m.tasks[r"\aineo\x"], "aineo.exe autostart x");
    m.processes.set_task_enabled(true);
    let view = crate::settings::describe_with_host(&m.home, &m.processes, "x").unwrap();
    assert_eq!(view.toggles[0].state, "off");
    assert_eq!(
        toggle::set(&m.home, &m.processes, "x", "boot", true)
            .unwrap()
            .state,
        "on"
    );
    m.restore().unwrap();
    assert!(!m.dir.join("autostart.json").exists());
    assert_eq!(m.tasks[r"\Old"], "原 XML");
}

#[test]
fn 还原前核对接管备份() {
    // 场景：迁移后自启备份与迁移记录不符，还原不得删除被替换的备份（issue #008）
    let mut m = Machine::new();
    m.task();
    m.migrate().unwrap();
    let path = m.dir.join("autostart.json");
    fs::write(&path, r#"{"enabled":true,"original":"不匹配"}"#).unwrap();
    assert!(m.restore().is_err());
    assert!(path.exists() && m.dir.join("migration.json").exists());
    assert_eq!(m.tasks[r"\aineo\x"], "aineo.exe autostart x");
}

#[test]
fn 接管写清单失败时撤销任务变更() {
    // 场景：接管保存清单时遇到已有临时文件，原任务和清单都恢复（issue #008）
    let mut m = Machine::new();
    m.task();
    let before = m.manifest();
    let tmp = m.dir.join("aineo.migration.tmp");
    fs::write(&tmp, "已占用").unwrap();
    assert!(takeover_with(&m.home.clone(), "x", None, &mut m).is_err());
    assert_eq!(m.tasks, BTreeMap::from([(r"\Old".into(), "原 XML".into())]));
    assert_eq!(m.manifest(), before);
    assert!(!m.dir.join("autostart.json").exists());
    assert_eq!(read(&tmp).unwrap(), "已占用");
}
