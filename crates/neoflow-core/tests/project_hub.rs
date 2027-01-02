use neoflow_core::{
    home::Home,
    projects::{self, Board},
};
use serde_json::{Value, json};
use std::fs;

fn change(h: &Home, v: Value) -> Result<Board, Box<dyn std::error::Error>> {
    Ok(projects::edit(
        h,
        Some(projects::load(h)?.revision),
        serde_json::from_value(v)?,
    )?)
}
fn create(name: &str, resources: Value) -> Value {
    json!({"action":"create","name":name,"goal":"收到通知","steps":["构建","验收"],"resources":resources})
}

fn isolated(name: &str) -> bool {
    if std::env::var_os("NEOFLOW_TOOL_TEST").is_some() {
        return false;
    }
    let dir = tempfile::tempdir().unwrap();
    let mut cmd = std::process::Command::new(std::env::current_exe().unwrap());
    for key in [
        "USERPROFILE",
        "HOME",
        "CODEX_HOME",
        "CLAUDE_CONFIG_DIR",
        "ANDROID_HOME",
        "ANDROID_SDK_ROOT",
        "ANDROID_AVD_HOME",
        "ANDROID_USER_HOME",
        "PATH",
    ] {
        cmd.env(key, dir.path());
    }
    let result = cmd
        .env("NEOFLOW_TOOL_TEST", "1")
        .args(["--exact", name])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stdout)
    );
    true
}

#[test]
fn 自动发现的技能只登记一次且新项目注入双入口() {
    // 场景：两个项目选同一发现项，保留一个原件，旧目录只登记
    if isolated("自动发现的技能只登记一次且新项目注入双入口") {
        return;
    }
    let tmp = tempfile::tempdir().unwrap();
    let h = Home::new(tmp.path());
    let folder = tmp.path().join("skills/android-ui");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("SKILL.md"), "共享正文").unwrap();
    fs::create_dir(tmp.path().join("skills/empty")).unwrap();
    let found = projects::discover(&h).unwrap();
    let skills: Vec<_> = found
        .resources
        .iter()
        .filter(|r| r.name == "android-ui")
        .collect();
    assert_eq!(skills.len(), 1);
    let id = &skills[0].id;
    assert!(!tmp.path().join("projects.json").exists());
    change(&h, create("甲", json!([id]))).unwrap();
    let b = change(&h, create("乙", json!([id]))).unwrap();
    assert_eq!(b.resources.len(), 1);
    for dir in [".agents", ".claude"] {
        let file = b.projects[0]
            .path
            .join(dir)
            .join(format!("skills/neoflow-{id}/SKILL.md"));
        let body = fs::read_to_string(file).unwrap();
        assert!(body.contains("android-ui") && body.contains("neoflow project brief p2"));
        assert!(!body.contains("共享正文") && !body.contains(&*tmp.path().to_string_lossy()));
    }
    let old = tmp.path().join("existing");
    fs::create_dir(&old).unwrap();
    let mut import = create("旧项目", json!([id]));
    import["path"] = json!(old);
    change(&h, import).unwrap();
    assert_eq!(fs::read_dir(old).unwrap().count(), 0);
}

#[test]
fn 发现后原件被移走时拒绝建项() {
    // 场景：已预览的技能失效时，禁止留下目录和登记
    if isolated("发现后原件被移走时拒绝建项") {
        return;
    }
    let tmp = tempfile::tempdir().unwrap();
    let h = Home::new(tmp.path());
    let folder = tmp.path().join("skills/transient");
    fs::create_dir_all(&folder).unwrap();
    let file = folder.join("SKILL.md");
    fs::write(&file, "正文").unwrap();
    let found = projects::discover(&h).unwrap();
    let r = found
        .resources
        .iter()
        .find(|r| r.name == "transient")
        .unwrap();
    fs::remove_file(file).unwrap();
    assert!(change(&h, create("甲", json!([r.id]))).is_err());
    assert!(projects::load(&h).unwrap().resources.is_empty());
    assert!(!tmp.path().join("projects/甲").exists());
}

#[test]
fn 内置适配技能按需注入可离线使用() {
    // 场景：只选择平板技能时，两端均获得对应的离线内容
    if isolated("内置适配技能按需注入可离线使用") {
        return;
    }
    let tmp = tempfile::tempdir().unwrap();
    let h = Home::new(tmp.path());
    let board = change(&h, create("平板", json!(["builtin-tablet"]))).unwrap();
    assert_eq!(board.resources.len(), 1);
    for provider in [".agents", ".claude"] {
        let content = fs::read_to_string(
            board.projects[0]
                .path
                .join(provider)
                .join("skills/neoflow-builtin-tablet/SKILL.md"),
        )
        .unwrap();
        assert!(content.contains("双栏") && content.contains("选中项"));
    }
}
#[test]
fn 发现共享组件和已有模拟器并去重() {
    // 场景：本地共享组件和 AVD 的候选在登记后消失，继续用原来的资源
    if isolated("发现共享组件和已有模拟器并去重") {
        return;
    }
    let tmp = tempfile::tempdir().unwrap();
    let h = Home::new(tmp.path());
    fs::create_dir_all(tmp.path().join("components/glass")).unwrap();
    fs::create_dir_all(tmp.path().join("android-avd")).unwrap();
    fs::write(
        tmp.path().join("android-avd/Pixel_35.ini"),
        "target=android-35",
    )
    .unwrap();
    let found = projects::discover(&h).unwrap();
    let ids: Vec<_> = found
        .resources
        .iter()
        .filter(|r| r.name == "glass" || r.target == "Pixel_35")
        .map(|r| r.id.clone())
        .collect();
    assert_eq!(ids.len(), 2);
    change(&h, create("甲", json!(ids))).unwrap();
    assert!(
        !projects::discover(&h)
            .unwrap()
            .resources
            .iter()
            .any(|r| ids.contains(&r.id))
    );
}

#[test]
fn 只补齐缺失入口并保护手改文件() {
    // 场景：Claude 入口缺失而 Codex 有手改，补齐后重试不覆盖
    let tmp = tempfile::tempdir().unwrap();
    let h = Home::new(tmp.path());
    let skill = tmp.path().join("SKILL.md");
    fs::write(&skill, "共用技能").unwrap();
    change(
        &h,
        json!({"action":"resource","name":"审查","kind":"skill","target":skill}),
    )
    .unwrap();
    let board = change(&h, create("甲", json!(["r1"]))).unwrap();
    let path = &board.projects[0].path;
    let codex = path.join(".agents/skills/neoflow-r1/SKILL.md");
    let claude = path.join(".claude/skills/neoflow-r1/SKILL.md");
    fs::write(&codex, "手动修改").unwrap();
    fs::remove_file(&claude).unwrap();
    let check = projects::check_skills(&h, "p2").unwrap();
    assert!(check.managed);
    assert_eq!(check.items[0].codex, "已改动");
    assert_eq!(check.items[0].claude, "缺失");
    assert!(!claude.exists());
    assert!(projects::fill_skills(&h, "p2", 1).is_err());
    let result = projects::fill_skills(&h, "p2", 2).unwrap();
    assert_eq!(result.filled, 1);
    assert_eq!(result.items[0].claude, "就绪");
    assert_eq!(fs::read_to_string(codex).unwrap(), "手动修改");
    assert_eq!(projects::fill_skills(&h, "p2", 2).unwrap().filled, 0);
    fs::remove_file(&skill).unwrap();
    fs::remove_file(&claude).unwrap();
    let missing = projects::fill_skills(&h, "p2", 2).unwrap();
    assert_eq!(missing.items[0].source, "缺失");
    assert!(!claude.exists());
}

#[test]
fn 既有目录只检查不补齐() {
    // 场景：已登记的外部项目无入口时，不写入原工程
    let tmp = tempfile::tempdir().unwrap();
    let h = Home::new(tmp.path());
    let path = tmp.path().join("existing");
    fs::create_dir(&path).unwrap();
    let mut import = create("已有", json!([]));
    import["path"] = json!(path);
    change(&h, import).unwrap();
    assert!(!projects::check_skills(&h, "p1").unwrap().managed);
    assert!(projects::fill_skills(&h, "p1", 1).is_err());
    assert_eq!(fs::read_dir(path).unwrap().count(), 0);
}

#[test]
fn 新项目复用同一技能和步骤() {
    // 场景：两次建项引用同一个本地 Skill，工作流和指引可从磁盘重读。
    let tmp = tempfile::tempdir().unwrap();
    let h = Home::new(tmp.path());
    let skill = tmp.path().join("SKILL.md");
    fs::write(&skill, "原始技能").unwrap();
    change(
        &h,
        json!({"action":"resource","name":"审查","kind":"skill","target":skill}),
    )
    .unwrap();
    change(
        &h,
        json!({"action":"template","name":"手机","steps":["构建","验收"],"resources":["r1"]}),
    )
    .unwrap();
    change(&h, create("甲", json!(["r1"]))).unwrap();
    change(&h, create("乙", json!(["r1"]))).unwrap();
    let saved = projects::load(&h).unwrap();
    assert_eq!(saved.resources.len(), 1);
    assert_eq!(saved.templates[0].steps, ["构建", "验收"]);
    for p in saved.projects {
        assert_eq!(p.resources, ["r1"]);
        for name in ["AGENTS.md", "CLAUDE.md"] {
            let text = fs::read_to_string(p.path.join(name)).unwrap();
            assert!(text.contains("SKILL.md") && text.contains("验收"));
            assert!(!text.contains("原始技能"));
        }
    }
    assert_eq!(fs::read_to_string(&skill).unwrap(), "原始技能");
}

#[test]
fn 管理项目只改变登记() {
    // 场景：登记已有目录，合并、恢复、归档和移除都保留用户文件。
    let tmp = tempfile::tempdir().unwrap();
    let h = Home::new(tmp.path());
    let path = tmp.path().join("repo");
    fs::create_dir(&path).unwrap();
    fs::write(path.join("AGENTS.md"), "自有指引").unwrap();
    let mut import = create("甲", json!([]));
    import["path"] = json!(path);
    change(&h, import.clone()).unwrap();
    import["name"] = json!("同一路径");
    assert!(change(&h, import).is_err());
    change(&h, create("乙", json!([]))).unwrap();
    change(&h, json!({"action":"merge","project":"p1","into":"p2"})).unwrap();
    assert_eq!(
        projects::load(&h)
            .unwrap()
            .projects
            .iter()
            .find(|p| p.id == "p1")
            .unwrap()
            .parent
            .as_deref(),
        Some("p2")
    );
    for stage in ["later", "archived"] {
        change(&h, json!({"action":"move","project":"p1","stage":stage})).unwrap();
    }
    change(&h, json!({"action":"remove","project":"p1"})).unwrap();
    assert_eq!(
        fs::read_to_string(path.join("AGENTS.md")).unwrap(),
        "自有指引"
    );
}

#[test]
fn 同一根目录串行借还() {
    // 场景：多个会话抢用同一台设备，重试不重排，旧票不能释放下一位。
    let tmp = tempfile::tempdir().unwrap();
    let h = Home::new(tmp.path());
    change(
        &h,
        json!({"action":"resource","kind":"device","name":"模拟器","target":"Pixel_35"}),
    )
    .unwrap();
    change(&h, create("甲", json!(["r1"]))).unwrap();
    change(&h, create("乙", json!(["r1"]))).unwrap();
    let first = projects::borrow(&h, "p2", "r1", "worker-a").unwrap();
    assert_eq!(first.position, 0);
    let again = projects::borrow(&h, "p2", "r1", "worker-a").unwrap();
    assert_eq!(again.ticket, first.ticket);
    let other = projects::borrow(&h, "p3", "r1", "worker-b").unwrap();
    assert_eq!(other.position, 1);
    assert!(
        change(
            &h,
            json!({"action":"move","project":"p2","stage":"archived"})
        )
        .is_err()
    );
    assert!(projects::release(&h, &first.ticket, "worker-b").is_err());
    projects::release(&h, &first.ticket, "worker-a").unwrap();
    assert!(projects::release(&h, &first.ticket, "worker-a").is_err());
    assert_eq!(
        projects::borrow(&h, "p3", "r1", "worker-b")
            .unwrap()
            .position,
        0
    );
}

#[test]
fn 想法转为项目或待办时只消费一次() {
    // 场景：以想法立项时创建失败，想法保留；并入待办后同一操作不能再次追加。
    let tmp = tempfile::tempdir().unwrap();
    let h = Home::new(tmp.path());
    change(&h, json!({"action":"note","text":"增加组件"})).unwrap();
    let mut input = create("../bad", json!([]));
    input["idea"] = json!("i1");
    assert!(change(&h, input).is_err());
    change(&h, create("甲", json!([]))).unwrap();
    let add = json!({"action":"attach","idea":"i1","project":"p2"});
    change(&h, add.clone()).unwrap();
    assert!(change(&h, add).is_err());
    let board = projects::load(&h).unwrap();
    assert_eq!(board.projects[0].later, "增加组件");
    assert!(board.ideas.is_empty());
}

#[test]
fn 并发借用只有一个使用者() {
    // 场景：不同会话并发申请同一台设备，每个位置只出现一次，队首之外不返回设备目标。
    let tmp = tempfile::tempdir().unwrap();
    let h = Home::new(tmp.path());
    change(
        &h,
        json!({"action":"resource","name":"手机","target":"existing","kind":"device"}),
    )
    .unwrap();
    change(&h, create("项目", json!(["r1"]))).unwrap();
    let mut positions = std::thread::scope(|scope| {
        let jobs = (0..4)
            .map(|n| {
                let home = &h;
                scope.spawn(move || {
                    projects::borrow(home, "p2", "r1", &format!("session-{n}")).unwrap()
                })
            })
            .collect::<Vec<_>>();
        jobs.into_iter()
            .map(|job| {
                let lease = job.join().unwrap();
                assert_eq!(lease.target.is_some(), lease.position == 0);
                lease.position
            })
            .collect::<Vec<_>>()
    });
    positions.sort();
    assert_eq!(positions, [0, 1, 2, 3]);
}

#[test]
fn 排期上限和重复完成受保护() {
    // 场景：两个项目争取同一名额，首项完成时拒绝旧步骤重放，并释放名额。
    let tmp = tempfile::tempdir().unwrap();
    let h = Home::new(tmp.path());
    change(&h, create("甲", json!([]))).unwrap();
    change(&h, create("乙", json!([]))).unwrap();
    change(&h, json!({"action":"limit","limit":1})).unwrap();
    let schedule = |id: &str| change(&h, json!({"action":"move","project":id,"stage":"active"}));
    schedule("p1").unwrap();
    assert!(schedule("p2").is_err());
    let advance = |step: usize| change(&h, json!({"action":"advance","project":"p1","step":step}));
    advance(0).unwrap();
    assert!(advance(0).is_err());
    advance(1).unwrap();
    schedule("p2").unwrap();
    assert!(
        projects::load(&h)
            .unwrap()
            .brief("p1")
            .unwrap()
            .contains("[x] 验收")
    );
}

#[test]
fn 拒绝越界和过期写入() {
    // 场景：越界建项、覆盖已有目录、引用缺失或旧版本提交应失败，原始记录保留。
    let tmp = tempfile::tempdir().unwrap();
    let h = Home::new(tmp.path());
    for name in ["../out", "a/b", "..", "a:b"] {
        assert!(change(&h, create(name, json!([]))).is_err());
    }
    assert!(change(&h, create("甲", json!(["r9"]))).is_err());
    change(&h, create("甲", json!([]))).unwrap();
    assert!(
        projects::edit(
            &h,
            Some(0),
            serde_json::from_value(create("乙", json!([]))).unwrap()
        )
        .is_err()
    );
    assert!(change(&h, create("甲", json!([]))).is_err());
    assert_eq!(projects::load(&h).unwrap().projects.len(), 1);
    assert!(!tmp.path().join("projects/乙").exists());
}

#[test]
fn 一句话开工和排期一起提交() {
    // 场景：从首页设目标，排期成功同步默认验收，满额则不留下半次修改（issue #031）
    let tmp = tempfile::tempdir().unwrap();
    let h = Home::new(tmp.path());
    change(&h, create("甲", json!([]))).unwrap();
    change(&h, create("乙", json!([]))).unwrap();
    change(&h, json!({"action":"limit","limit":1})).unwrap();
    let start =
        |id: &str, goal: &str| change(&h, json!({"action":"start","project":id,"goal":goal}));
    let board = start("p1", "修复重复提醒").unwrap();
    let p = &board.projects[0];
    assert_eq!(p.id, "p1");
    assert_eq!(p.stage, projects::Stage::Active);
    assert_eq!(p.acceptance, "修复重复提醒");
    assert!(start("p2", "不应保存").is_err());
    assert!(start("p1", " ").is_err());
    let saved = projects::load(&h).unwrap();
    assert_eq!(saved.revision, board.revision);
    assert_eq!(saved.projects[1].goal, "收到通知");
    change(&h, json!({"action":"update","project":"p1","goal":"修复重复提醒","acceptance":"一天只响一次","later":"下轮","agent":"AI","blocker":"","steps":["构建","验收"],"resources":[]})).unwrap();
    change(&h, json!({"action":"advance","project":"p1","step":0})).unwrap();
    let board = start("p1", "完成验收").unwrap();
    let p = &board.projects[0];
    assert_eq!(p.acceptance, "一天只响一次");
    assert_eq!(p.goal, "完成验收");
    assert_eq!(p.completed, 1);
    assert_eq!(p.later, "下轮");
    change(
        &h,
        json!({"action":"move","project":"p1","stage":"archived"}),
    )
    .unwrap();
    assert!(start("p1", "恢复").is_err());
}

#[test]
fn 项目总览区分待提交和待推送() {
    // 场景：同一分支有本地提交和多类文件变化，无上游、普通目录和缺失目录分别显示
    let tmp = tempfile::tempdir().unwrap();
    let h = Home::new(tmp.path());
    change(&h, create("普通", json!([]))).unwrap();
    change(&h, create("失效", json!([]))).unwrap();
    let board = change(&h, create("日程", json!([]))).unwrap();
    let p = &board.projects[0];
    fs::rename(&board.projects[1].path, tmp.path().join("已移走")).unwrap();
    let git = |args: &[&str]| {
        let out = std::process::Command::new("git")
            .current_dir(&p.path)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", tmp.path().join("no-config"))
            .args([
                "-c",
                "core.hooksPath=/dev/null",
                "-c",
                "user.name=Test",
                "-c",
                "user.email=test@example.org",
            ])
            .args(args)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
    };
    git(&["init", "-b", "main"]);
    let initial = p.git_status().unwrap().unwrap();
    assert_eq!(initial.branch, "main");
    assert!(initial.upstream.is_none() && initial.ahead.is_none());
    assert_eq!(initial.changed, 2);
    git(&["add", "."]);
    git(&["commit", "-m", "起点"]);
    git(&["remote", "add", "origin", "."]);
    git(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
    git(&["branch", "--set-upstream-to=origin/main"]);
    assert_eq!(p.git_status().unwrap().unwrap().ahead, Some(0));
    git(&["commit", "--allow-empty", "-m", "本地提交"]);
    fs::write(p.path.join("AGENTS.md"), "已暂存").unwrap();
    git(&["add", "AGENTS.md"]);
    fs::write(p.path.join("AGENTS.md"), "继续修改").unwrap();
    fs::write(p.path.join("新 功能.txt"), "未跟踪").unwrap();
    let rows = board.git_overview(None);
    assert!(rows[1].error.is_some());
    assert!(rows[2].status.is_none() && rows[2].error.is_none());
    let status = rows[0].status.as_ref().unwrap();
    assert_eq!(status.upstream.as_deref(), Some("origin/main"));
    assert_eq!((status.ahead, status.behind), (Some(1), Some(0)));
    assert_eq!(status.changed, 2);
    assert!(
        status
            .files
            .iter()
            .any(|f| f.path == "新 功能.txt" && f.code == "??")
    );
    assert!(
        status
            .files
            .iter()
            .any(|f| f.path == "AGENTS.md" && f.code == "MM")
    );
    git(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
    git(&["switch", "-c", "older", "HEAD~1"]);
    git(&["branch", "--set-upstream-to=origin/main"]);
    assert_eq!(p.git_status().unwrap().unwrap().behind, Some(1));
    git(&["switch", "--detach"]);
    assert!(p.git_status().unwrap().unwrap().detached);
}

#[test]
fn 只看登记仓库最近提交() {
    // 场景：已有工程显示本地提交，普通子目录不继承上级仓库，缺失目录独立报错（issue #031）
    let tmp = tempfile::tempdir().unwrap();
    let h = Home::new(tmp.path());
    let board = change(&h, create("甲", json!([]))).unwrap();
    let p = &board.projects[0];
    let git = |args: &[&str]| {
        let result = std::process::Command::new("git")
            .current_dir(&p.path)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", tmp.path().join("no-user-config"))
            .env("GIT_COMMITTER_DATE", "2026-12-31T12:00:00+0800")
            .args([
                "-c",
                "user.name=Test",
                "-c",
                "user.email=test@example.org",
                "-c",
                "core.hooksPath=/dev/null",
            ])
            .args(args)
            .output()
            .unwrap();
        assert!(result.status.success(), "{:?}", result.status);
    };
    git(&["init"]);
    assert_eq!(p.latest_commit().unwrap(), None);
    git(&["commit", "--allow-empty", "-m", "第一版"]);
    git(&["commit", "--allow-empty", "-m", "修复提醒"]);
    assert_eq!(
        p.latest_commit().unwrap().as_deref(),
        Some("2026-12-31 修复提醒")
    );
    let dir = p.path.join("子目录");
    fs::create_dir(&dir).unwrap();
    let mut sub = create("乙", json!([]));
    sub["path"] = json!(dir);
    let saved = change(&h, sub).unwrap();
    assert_eq!(saved.projects[0].latest_commit().unwrap(), None);
    fs::remove_dir(&dir).unwrap();
    assert!(saved.projects[0].latest_commit().is_err());
    assert_eq!(
        saved.projects[1].latest_commit().unwrap().as_deref(),
        Some("2026-12-31 修复提醒")
    );
}
