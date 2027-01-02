use neoflow_core::{
    home::Home,
    projects::{self, experience as exp},
};
use serde_json::json;
use std::fs;

fn setup() -> (tempfile::TempDir, Home) {
    let tmp = tempfile::tempdir().unwrap();
    let h = Home::new(tmp.path());
    for name in ["来源", "目标"] {
        let v =
            json!({"action":"create","name":name,"steps":["验证"],"resources":[],"goal":"试用"});
        projects::edit(&h, None, serde_json::from_value(v).unwrap()).unwrap();
    }
    (tmp, h)
}
fn draft() -> exp::Draft {
    serde_json::from_value(json!({
        "project":"p1","title":"玻璃顶栏","summary":"滚动背景在标题栏下模糊透出","keywords":"半透明 折射","exclude":"物理 计算器"
    })).unwrap()
}
#[test]
fn 效果描述召回组件且忽略明确排除的用途() {
    // 场景：旧项目首次保存后，描述效果能找回，反例与无关需求没有匹配
    let (_tmp, h) = setup();
    assert!(exp::search(&h, "").unwrap().is_empty());
    let entry = exp::save(&h, draft(), vec![]).unwrap();
    assert_eq!(
        exp::search(&h, "希望看到标题栏下模糊过的页面").unwrap()[0].id,
        entry.id
    );
    assert!(exp::search(&h, "物理折射计算器").unwrap().is_empty());
    assert!(exp::search(&h, "导出账单").unwrap().is_empty());
    assert!(
        projects::load(&h)
            .unwrap()
            .brief("p2")
            .unwrap()
            .contains("experience search")
    );
}
#[test]
fn 长句仅零星重合时不推荐且支持按符号定位() {
    // 场景：需求和经验恰好共享两个零散词时应避免误荐，指定实现名时应能找到原件
    let (_tmp, h) = setup();
    let entry = exp::save(
        &h,
        exp::Draft {
            summary: "普通文本框提供语音输入".into(),
            keywords: "口令框".into(),
            symbol: "DictationTarget.restore".into(),
            ..draft()
        },
        vec![],
    )
    .unwrap();
    assert!(
        exp::search(&h, "为普通账号生成一个随机口令")
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        exp::search(&h, "DictationTarget.restore").unwrap()[0].id,
        entry.id
    );
}

#[test]
fn 源码变化可核对且禁止读取项目外文件() {
    // 场景：登记源码后移动或更改，详情保留原始版本，并拒绝路径越界
    let (_tmp, h) = setup();
    let path = projects::load(&h)
        .unwrap()
        .projects
        .into_iter()
        .find(|p| p.id == "p1")
        .unwrap()
        .path
        .join("View.kt");
    fs::write(&path, "A").unwrap();
    let entry = exp::save(
        &h,
        exp::Draft {
            source: "View.kt".into(),
            ..draft()
        },
        vec![],
    )
    .unwrap();
    assert_eq!(exp::get(&h, &entry.id).unwrap().status, "原件一致");
    fs::write(&path, "B").unwrap();
    assert_eq!(exp::get(&h, &entry.id).unwrap().status, "原件已变化");
    fs::remove_file(path).unwrap();
    assert_eq!(exp::get(&h, &entry.id).unwrap().status, "原件已缺失");
    assert!(
        exp::save(
            &h,
            exp::Draft {
                source: "../目标/AGENTS.md".into(),
                ..draft()
            },
            vec![]
        )
        .is_err()
    );
    assert!(
        exp::save(
            &h,
            exp::Draft {
                project: "p666".into(),
                ..draft()
            },
            vec![]
        )
        .is_err()
    );
}
#[test]
fn 只导出认可且原件仍一致的摘要() {
    // 场景：在公开仓库之外生成对照检索资料，隐藏历史和批注，原件变化后再次导出不含旧记录
    let (_tmp, h) = setup();
    let dir = projects::load(&h)
        .unwrap()
        .projects
        .into_iter()
        .find(|p| p.id == "p1")
        .unwrap()
        .path;
    fs::write(dir.join("Bar.kt"), "initial").unwrap();
    let item = exp::save(
        &h,
        exp::Draft {
            source: "Bar.kt".into(),
            history: "仅本机".into(),
            notes: "未选草图".into(),
            ..draft()
        },
        vec![],
    )
    .unwrap();
    assert_eq!(exp::export(&h).unwrap().read_dir().unwrap().count(), 0);
    exp::approve(&h, &item.id, true).unwrap();
    let folder = exp::export(&h).unwrap();
    let text = fs::read_to_string(folder.join(format!("{}.md", item.id))).unwrap();
    assert!(text.contains("玻璃顶栏"));
    assert!(!text.contains("仅本机") && !text.contains("未选草图"));
    fs::write(dir.join("Bar.kt"), "updated").unwrap();
    assert_eq!(exp::export(&h).unwrap().read_dir().unwrap().count(), 0);
}

#[test]
fn 追溯功能时仅展示对应文件提交及检查点() {
    // 场景：来源仓库带 Entire 标记，保存并追溯要能找到代码对应的提交与检查点
    let (_tmp, h) = setup();
    let dir = projects::load(&h)
        .unwrap()
        .projects
        .into_iter()
        .find(|p| p.id == "p1")
        .unwrap()
        .path;
    let run = |args: &[&str]| {
        assert!(
            std::process::Command::new("git")
                .current_dir(&dir)
                .args([
                    "-c",
                    "user.name=Tester",
                    "-c",
                    "user.email=test@example.invalid",
                    "-c",
                    "commit.gpgSign=false",
                    "-c",
                    "core.hooksPath=disabled"
                ])
                .args(args)
                .output()
                .unwrap()
                .status
                .success()
        );
    };
    run(&["init"]);
    fs::write(dir.join("Bar.kt"), "original").unwrap();
    run(&["add", "Bar.kt"]);
    run(&["commit", "-m", "Glass", "-m", "Entire-Checkpoint: 123abc"]);
    run(&["commit", "--allow-empty", "-m", "Other"]);
    let item = exp::save(
        &h,
        exp::Draft {
            source: "Bar.kt".into(),
            ..draft()
        },
        vec![],
    )
    .unwrap();
    assert_eq!(item.version.checkpoint, "123abc");
    assert!(!item.version.modified);
    let log = exp::trace(&h, &item.id).unwrap();
    assert!(log.contains("Glass") && log.contains("Entire-Checkpoint: 123abc"));
    assert!(!log.contains("Other"));
    fs::rename(dir.join(".git"), dir.join("old-git")).unwrap();
    assert_eq!(exp::get(&h, &item.id).unwrap().status, "来源提交已缺失");
    run(&["init"]);
    let pending = exp::save(
        &h,
        exp::Draft {
            source: "Bar.kt".into(),
            ..draft()
        },
        vec![],
    )
    .unwrap();
    assert!(pending.version.modified);
    assert!(pending.version.commit.is_empty());
}

#[test]
fn 历史查询仅允许已登记的来源项目() {
    // 场景：指定已移除的项目时，历史查询应该在调用本地历史工具前拒绝请求
    let (_tmp, h) = setup();
    let err = exp::history(&h, "p999", "glass").unwrap_err().to_string();
    assert!(err.contains("项目未登记"));
}

#[test]
fn 双图收录与人工认可独立于测试结论() {
    // 场景：两张冻结图能按原顺序读回，重试保留已认可状态，坏图避免部分保存
    let (_tmp, h) = setup();
    let png = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+jRZkAAAAASUVORK5CYII=";
    assert!(exp::save(&h, draft(), vec![png.into(), "bad".into()]).is_err());
    assert!(exp::search(&h, "").unwrap().is_empty());
    let images = vec![png.into(), png.into()];
    let item = exp::save(&h, draft(), images.clone()).unwrap();
    exp::approve(&h, &item.id, true).unwrap();
    assert!(exp::save(&h, draft(), images.clone()).unwrap().approved);
    assert_eq!(exp::images(&h, &item.id).unwrap(), images);
    assert!(
        exp::get(&h, &item.id)
            .unwrap()
            .draft
            .verification
            .is_empty()
    );
}
