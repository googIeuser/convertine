mod support;
use convertine_core::*;
use std::{
    fs,
    sync::Arc,
    time::{Duration, Instant},
};
#[test]
fn watch_is_opt_in_stable_deduplicated_and_persistent() {
    let d = tempfile::tempdir().unwrap();
    let watched = d.path().join("watch");
    fs::create_dir(&watched).unwrap();
    let profiles = Arc::new(profiles::ProfileStore::open(&d.path().join("settings.db")).unwrap());
    let mut p = profiles::builtins().pop().unwrap();
    p.name = "Auto".into();
    p.filters = vec![Format::Png];
    p.to = Format::Webp;
    p.builtin = false;
    p.output_dir = Some(watched.join("out"));
    profiles.save(&p).unwrap();
    let rules = Arc::new(automation::AutomationStore::open(&d.path().join("rules.db")).unwrap());
    let rule = automation::Rule {
        id: 0,
        name: "Test".into(),
        folder: watched.clone(),
        profile: p.name.clone(),
        enabled: false,
    };
    let id = rules.save(&rule, &profiles).unwrap();
    let q = Arc::new(Queue::open(&d.path().join("queue.db")).unwrap());
    let worker = q.start(2, Arc::new(|| {}));
    let watcher = automation::WatchRuntime::start(
        rules.clone(),
        profiles.clone(),
        q.clone(),
        Duration::from_millis(200),
    )
    .unwrap();
    let file = watched.join("çalışma.png");
    image::DynamicImage::new_rgb8(3, 4).save(&file).unwrap();
    std::thread::sleep(Duration::from_millis(700));
    assert!(q.list().unwrap().is_empty());
    rules
        .save(
            &automation::Rule {
                id,
                enabled: true,
                ..rule.clone()
            },
            &profiles,
        )
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(15);
    while !watched.join("out/çalışma.webp").exists() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(watched.join("out/çalışma.webp").exists());
    fs::copy(&file, watched.join("same.png")).unwrap();
    fs::copy(&file, watched.join(".convertine-test.partial")).unwrap();
    std::thread::sleep(Duration::from_secs(2));
    assert_eq!(q.list().unwrap().len(), 1);
    watcher.stop();
    worker.stop();
    drop(watcher);
    let watcher = automation::WatchRuntime::start(
        rules.clone(),
        profiles,
        q.clone(),
        Duration::from_millis(100),
    )
    .unwrap();
    std::thread::sleep(Duration::from_secs(2));
    assert_eq!(q.list().unwrap().len(), 1);
    assert!(!rules.activity(20).unwrap().is_empty());
    watcher.stop();
}

#[test]
fn disabled_rules_remain_controllable_after_input_or_profile_disappears() {
    let d = tempfile::tempdir().unwrap();
    let folder = d.path().join("input");
    fs::create_dir(&folder).unwrap();
    let profiles = profiles::ProfileStore::open(&d.path().join("profiles.db")).unwrap();
    let mut p = profiles::builtins().pop().unwrap();
    p.name = "Transient".into();
    p.builtin = false;
    p.output_dir = Some(d.path().join("output"));
    profiles.save(&p).unwrap();
    let store = automation::AutomationStore::open(&d.path().join("rules.db")).unwrap();
    let mut r = automation::Rule {
        id: 0,
        name: "Stop me".into(),
        folder: folder.clone(),
        profile: p.name.clone(),
        enabled: true,
    };
    r.id = store.save(&r, &profiles).unwrap();
    profiles.delete(&p.name).unwrap();
    fs::remove_dir(folder).unwrap();
    r.enabled = false;
    store.save(&r, &profiles).unwrap();
    assert!(!store.list().unwrap()[0].enabled);
}
#[test]
fn deduplication_claim_and_job_survive_database_reopen() {
    let d = tempfile::tempdir().unwrap();
    let input = d.path().join("a.png");
    image::DynamicImage::new_rgb8(2, 2).save(&input).unwrap();
    let db = d.path().join("queue.db");
    let req = Request {
        inputs: vec![input],
        to: Format::Webp,
        output_dir: d.path().join("out"),
        options: Options::default(),
        conflict: Conflict::Rename,
    };
    let q = Queue::open(&db).unwrap();
    assert!(q.enqueue_once("rule:hash", &req).unwrap().is_some());
    drop(q);
    let q = Queue::open(&db).unwrap();
    assert!(q.enqueue_once("rule:hash", &req).unwrap().is_none());
    assert_eq!(q.page(QueueView::All, 0, 10).unwrap().total, 1);
}
