mod support;
use convertine_core::*;
use std::{
    fs,
    sync::Arc,
    time::{Duration, Instant},
};
struct Setup {
    _dir: tempfile::TempDir,
    folder: std::path::PathBuf,
    profiles: Arc<profiles::ProfileStore>,
    store: Arc<automation::AutomationStore>,
    q: Arc<Queue>,
    rule: automation::Rule,
}
fn setup() -> Setup {
    let d = tempfile::tempdir().unwrap();
    let folder = d.path().join("watch");
    fs::create_dir(&folder).unwrap();
    let profiles = Arc::new(profiles::ProfileStore::open(&d.path().join("profiles.db")).unwrap());
    let mut p = profiles::builtins().pop().unwrap();
    p.name = "Watch".into();
    p.filters = vec![Format::Png];
    p.output_dir = Some(d.path().join("output"));
    p.builtin = false;
    profiles.save(&p).unwrap();
    let store = Arc::new(automation::AutomationStore::open(&d.path().join("rules.db")).unwrap());
    let mut rule = automation::Rule {
        id: 0,
        name: "Watch".into(),
        folder: folder.clone(),
        profile: p.name,
        enabled: true,
    };
    rule.id = store.save(&rule, &profiles).unwrap();
    let q = Arc::new(Queue::open(&d.path().join("queue.db")).unwrap());
    Setup {
        folder,
        profiles,
        store,
        q,
        rule,
        _dir: d,
    }
}
fn wait_for(f: impl Fn() -> bool) {
    let until = Instant::now() + Duration::from_secs(8);
    while !f() && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(f());
}
#[test]
fn offline_root_is_rearmed_and_logs_use_real_rule() {
    let s = setup();
    fs::remove_dir(&s.folder).unwrap();
    let watch = automation::WatchRuntime::start(
        s.store.clone(),
        s.profiles.clone(),
        s.q.clone(),
        Duration::from_millis(50),
    )
    .unwrap();
    std::thread::sleep(Duration::from_millis(900));
    fs::create_dir(&s.folder).unwrap();
    std::thread::sleep(Duration::from_secs(2));
    image::DynamicImage::new_rgb8(3, 3)
        .save(s.folder.join("ready.png"))
        .unwrap();
    wait_for(|| !s.q.list().unwrap().is_empty());
    assert!(
        s.store
            .activity(100)
            .unwrap()
            .iter()
            .all(|a| a.rule_id == s.rule.id)
    );
    watch.stop();
}
#[test]
fn many_locked_files_do_not_starve_a_ready_file() {
    let s = setup();
    let mut handles = vec![];
    for i in 0..101 {
        let p = s.folder.join(format!("a{i:03}.png"));
        image::DynamicImage::new_rgb8(2, 2).save(&p).unwrap();
        handles.push(fs::File::options().write(true).open(p).unwrap());
    }
    image::DynamicImage::new_rgb8(3, 3)
        .save(s.folder.join("z-ready.png"))
        .unwrap();
    let watch = automation::WatchRuntime::start(
        s.store.clone(),
        s.profiles.clone(),
        s.q.clone(),
        Duration::from_millis(50),
    )
    .unwrap();
    wait_for(|| !s.q.list().unwrap().is_empty());
    watch.stop();
    drop(handles);
}
#[test]
fn restart_rescan_does_not_log_already_queued_files_as_duplicates() {
    let s = setup();
    for i in 0..3 {
        image::DynamicImage::new_rgb8(3 + i, 3)
            .save(s.folder.join(format!("p{i}.png")))
            .unwrap();
    }
    let start = || {
        automation::WatchRuntime::start(
            s.store.clone(),
            s.profiles.clone(),
            s.q.clone(),
            Duration::from_millis(50),
        )
        .unwrap()
    };
    let watch = start();
    wait_for(|| s.q.list().unwrap().len() == 3);
    drop(watch);
    let before = s.store.activity(100).unwrap().len();
    // A restart rescans the folder and revisits every unchanged file.
    let watch = start();
    std::thread::sleep(Duration::from_millis(1500));
    drop(watch);
    let activity = s.store.activity(100).unwrap();
    assert_eq!(s.q.list().unwrap().len(), 3);
    assert!(
        activity
            .iter()
            .all(|a| !a.message.contains("duplicate of #")),
        "{:?}",
        activity.iter().map(|a| &a.message).collect::<Vec<_>>()
    );
    assert_eq!(activity.len(), before);
}
#[test]
fn duplicate_skip_is_visible() {
    let s = setup();
    let a = s.folder.join("a.png");
    image::DynamicImage::new_rgb8(3, 3).save(&a).unwrap();
    let watch = automation::WatchRuntime::start(
        s.store.clone(),
        s.profiles.clone(),
        s.q.clone(),
        Duration::from_millis(50),
    )
    .unwrap();
    wait_for(|| !s.q.list().unwrap().is_empty());
    fs::copy(&a, s.folder.join("b.png")).unwrap();
    wait_for(|| {
        s.store
            .activity(100)
            .unwrap()
            .iter()
            .any(|a| a.message.contains("duplicate of #"))
    });
    watch.stop();
}
#[test]
fn watched_folder_inside_output_is_rejected_and_disable_validates() {
    let s = setup();
    let mut p = s.profiles.get("Watch").unwrap();
    p.output_dir = Some(s.folder.parent().unwrap().into());
    s.profiles.save(&p).unwrap();
    assert!(s.store.save(&s.rule, &s.profiles).is_err());
    let mut rule = s.rule.clone();
    rule.enabled = false;
    rule.name = "".into();
    assert!(s.store.save(&rule, &s.profiles).is_err());
}

#[test]
fn deleted_rule_ids_are_never_reused() {
    let s = setup();
    let old = s.rule.id;
    s.store.delete(old).unwrap();
    let mut next = s.rule.clone();
    next.id = 0;
    assert!(s.store.save(&next, &s.profiles).unwrap() > old);
}

#[test]
fn format_filter_precedes_hash_and_cache_is_versioned_and_persistent() {
    let s = setup();
    let wrong = s.folder.join("wrong.jpg");
    image::DynamicImage::new_rgb8(4, 4).save(&wrong).unwrap();
    let version = FileVersion::read(&wrong).unwrap().unwrap();
    let watch = automation::WatchRuntime::start(
        s.store.clone(),
        s.profiles.clone(),
        s.q.clone(),
        Duration::from_millis(50),
    )
    .unwrap();
    wait_for(|| {
        s.store
            .activity(100)
            .unwrap()
            .iter()
            .any(|a| a.path.ends_with("wrong.jpg") && a.message.contains("profile filter"))
    });
    assert!(s.store.cached_hash(&wrong, &version).unwrap().is_none());
    s.store.cache_hash(&wrong, &version, "hash").unwrap();
    assert_eq!(
        s.store.cached_hash(&wrong, &version).unwrap().as_deref(),
        Some("hash")
    );
    fs::write(&wrong, b"changed version").unwrap();
    let changed = FileVersion::read(&wrong).unwrap().unwrap();
    assert!(s.store.cached_hash(&wrong, &changed).unwrap().is_none());
    watch.stop();
    let reopened = automation::AutomationStore::open(&s._dir.path().join("rules.db")).unwrap();
    assert_eq!(
        reopened.cached_hash(&wrong, &version).unwrap().as_deref(),
        Some("hash")
    );
}

#[test]
fn shared_root_reenabled_rule_recovers_watching_state() {
    let s = setup();
    let mut other = s.rule.clone();
    other.id = 0;
    other.name = "Other".into();
    s.store.save(&other, &s.profiles).unwrap();
    let watch = automation::WatchRuntime::start(
        s.store.clone(),
        s.profiles.clone(),
        s.q.clone(),
        Duration::from_millis(50),
    )
    .unwrap();
    wait_for(|| {
        s.store
            .statuses()
            .unwrap()
            .iter()
            .any(|r| r.rule_id == s.rule.id && r.state == "watching")
    });
    let mut rule = s.rule.clone();
    rule.enabled = false;
    s.store.save(&rule, &s.profiles).unwrap();
    wait_for(|| {
        s.store
            .statuses()
            .unwrap()
            .iter()
            .any(|r| r.rule_id == rule.id && r.state == "paused")
    });
    rule.enabled = true;
    s.store.save(&rule, &s.profiles).unwrap();
    wait_for(|| {
        s.store
            .statuses()
            .unwrap()
            .iter()
            .any(|r| r.rule_id == rule.id && r.state == "watching")
    });
    watch.stop();
}
#[test]
fn unchanged_status_does_not_write_sqlite() {
    let s = setup();
    s.store.status(s.rule.id, "paused", "paused").unwrap();
    let db = rusqlite::Connection::open(s._dir.path().join("rules.db")).unwrap();
    db.execute_batch("CREATE TRIGGER deny_status BEFORE UPDATE ON watch_status BEGIN SELECT RAISE(FAIL,'unchanged status wrote');END;").unwrap();
    assert!(s.store.status(s.rule.id, "paused", "paused").is_ok());
}

#[test]
fn locked_file_is_retried_after_six_readiness_failures() {
    let s = setup();
    let p = s.folder.join("locked.png");
    image::DynamicImage::new_rgb8(2, 2).save(&p).unwrap();
    let handle = fs::File::options().write(true).open(&p).unwrap();
    let watch = automation::WatchRuntime::start(
        s.store.clone(),
        s.profiles.clone(),
        s.q.clone(),
        Duration::from_millis(10),
    )
    .unwrap();
    std::thread::sleep(Duration::from_secs(15));
    drop(handle);
    let until = Instant::now() + Duration::from_secs(30);
    while s.q.list().unwrap().is_empty() && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(100));
    }
    assert!(!s.q.list().unwrap().is_empty(), "locked file was abandoned");
    watch.stop();
}

#[test]
fn profile_used_by_rule_cannot_be_deleted() {
    let d = tempfile::tempdir().unwrap();
    let db = d.path().join("shared.sqlite");
    let profiles = profiles::ProfileStore::open(&db).unwrap();
    let mut p = profiles::builtins().pop().unwrap();
    p.name = "Custom".into();
    p.output_dir = Some(d.path().join("out"));
    p.builtin = false;
    profiles.save(&p).unwrap();
    let folder = d.path().join("watch");
    fs::create_dir(&folder).unwrap();
    let store = automation::AutomationStore::open(&db).unwrap();
    store
        .save(
            &automation::Rule {
                id: 0,
                name: "Uses profile".into(),
                folder,
                profile: p.name.clone(),
                enabled: true,
            },
            &profiles,
        )
        .unwrap();
    assert!(profiles.delete(&p.name).is_err());
    assert!(profiles.get(&p.name).is_ok());
}

#[test]
fn explicit_profile_create_is_case_insensitively_non_destructive() {
    let s = setup();
    let mut p = s.profiles.get("Watch").unwrap();
    let before = p.options.quality;
    p.name = "WATCH".into();
    p.options.quality = 12;
    assert!(s.profiles.create(&p).is_err());
    assert_eq!(s.profiles.get("Watch").unwrap().options.quality, before);
    s.profiles.save(&p).unwrap();
    assert_eq!(s.profiles.get("Watch").unwrap().options.quality, 12);
}
