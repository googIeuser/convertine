mod support;
use convertine_core::{distribution::*, *};

#[test]
fn invalid_saved_preferences_are_recoverable_but_save_is_strict() {
    let d = tempfile::tempdir().unwrap();
    let store = profiles::ProfileStore::open(&d.path().join("settings.db")).unwrap();
    store
        .set_setting("preferences", "{old-invalid-json")
        .unwrap();
    assert!(
        store.preferences().is_ok(),
        "saved JSON must not abort startup"
    );
    store
        .set_setting(
            "preferences",
            r##"{"jobs":99999,"memory_mib":0,"accent":"bad"}"##,
        )
        .unwrap();
    let p = store.preferences().unwrap();
    assert!(p.jobs <= max_workers());
    assert!(p.validate().is_ok());
    assert!(
        store
            .save_preferences(&Preferences { jobs: 0, ..p })
            .is_err()
    );
}

#[test]
fn retention_keeps_automation_dedupe_and_output_identity() {
    let d = tempfile::tempdir().unwrap();
    let source = d.path().join("source.png");
    image::DynamicImage::new_rgb8(2, 2).save(&source).unwrap();
    let db = d.path().join("queue.db");
    let q = Queue::open(&db).unwrap();
    let r = Request {
        inputs: vec![source],
        to: Format::Webp,
        output_dir: d.path().join("out"),
        options: Options::default(),
        conflict: Conflict::Rename,
    };
    let first = q.enqueue_once("17:original-hash", &r).unwrap().unwrap();
    q.drain(1).unwrap();
    let output = q.get(first).unwrap().result.unwrap().output;
    rusqlite::Connection::open(&db)
        .unwrap()
        .execute("UPDATE jobs SET updated_at=1", [])
        .unwrap();
    assert_eq!(q.prune(Retention::default()).unwrap(), 1);
    assert!(
        q.enqueue_once("17:original-hash", &r).unwrap().is_none(),
        "rescan must not repeat a pruned job"
    );
    assert!(q.is_output(&output).unwrap());
    drop(q);
    let q = Queue::open(&db).unwrap();
    assert!(q.enqueue_once("17:original-hash", &r).unwrap().is_none());
}

#[test]
fn report_redacts_relative_and_bare_names_but_keeps_technical_slashes() {
    for text in [
        "failed secret-photo.png",
        "error opening privatefilename",
        r#"{"path":"privatefilename","codec":"h264 / hevc"}"#,
        "error relative/family.csv",
        r"could not open ..\personal\tax.pdf",
        "{\"error\":\"private-report.docx\"}",
    ] {
        assert!(!redact(text).contains(text), "leaked: {text}");
    }
    for text in [
        "libjxl / libwebp / SQLite",
        "MIT / Apache-2.0",
        "h264 / hevc / vp9",
    ] {
        assert_eq!(redact(text), text);
    }
}

#[test]
fn hardware_policy_is_enforced_in_core_planning() {
    let store =
        profiles::ProfileStore::open(&profiles::ProfileStore::default_path().unwrap()).unwrap();
    store.save_preferences(&Preferences::default()).unwrap();
    let info = media::MediaInfo::default();
    let catalog = media::Catalog {
        encoders: Default::default(),
        muxers: Default::default(),
        hardware: Default::default(),
        fingerprint: String::new(),
        checked: 0,
    };
    let options = media::MediaOptions {
        video_codec: "h264_nvenc".into(),
        ..Default::default()
    };
    let error = media::plan(&info, Format::Mp4, &options, &catalog).unwrap_err();
    assert!(
        error.to_string().contains("Hardware encoding is disabled"),
        "{error}"
    );
}

#[test]
fn startup_recovers_an_unusable_temp_folder_and_keeps_the_old_value() {
    let d = tempfile::tempdir().unwrap();
    let store = profiles::ProfileStore::open(&d.path().join("settings.db")).unwrap();
    let blocked = d.path().join("a-file-not-a-folder");
    std::fs::write(&blocked, b"keep").unwrap();
    store
        .save_preferences(&Preferences {
            temp_dir: Some(blocked.clone()),
            ..Default::default()
        })
        .unwrap();
    let loaded = store.startup_preferences().unwrap();
    assert!(loaded.recovered);
    assert!(loaded.preferences.temp_dir.is_none());
    assert!(store.setting("preferences_backup").unwrap().is_some());
    assert_eq!(std::fs::read(blocked).unwrap(), b"keep");
}

#[test]
fn equal_or_older_releases_are_not_updates() {
    let current = semver::Version::parse(env!("CARGO_PKG_VERSION")).unwrap();
    let rebuilt = format!("v{current}+rebuilt");
    let next = format!("v{}.{}.{}", current.major, current.minor, current.patch + 1);
    for (tag, expected) in [
        (env!("CARGO_PKG_VERSION"), false),
        ("v0.0.9", false),
        (rebuilt.as_str(), false),
        (next.as_str(), true),
    ] {
        let release = release_from_json(&format!(r#"{{"tag_name":"{tag}","html_url":"https://github.com/googIeuser/convertine/releases/tag/{tag}"}}"#)).unwrap();
        let json = serde_json::to_value(release).unwrap();
        assert_eq!(json["update_available"], expected);
    }
}

#[test]
fn pending_jobs_keep_the_last_hidden_window_alive_until_drain() {
    use desktop::{IdleDecision, idle_with_jobs};
    assert_eq!(idle_with_jobs(0, false, false, 1), IdleDecision::Tray);
    assert_eq!(idle_with_jobs(0, false, false, 0), IdleDecision::Exit);
    assert_eq!(idle_with_jobs(1, false, false, 7), IdleDecision::Visible);
}

#[test]
fn completion_toasts_are_aggregated_until_the_batch_drains() {
    let d = tempfile::tempdir().unwrap();
    let q = Queue::open(&d.path().join("queue.db")).unwrap();
    let mut burst = CompletionBatch::new(q.latest_id().unwrap());
    for i in 0..5 {
        let path = d.path().join(format!("{i}.png"));
        image::DynamicImage::new_rgb8(2, 2).save(&path).unwrap();
        q.enqueue(&Request {
            inputs: vec![path],
            to: Format::Webp,
            output_dir: d.path().join("out"),
            options: Options::default(),
            conflict: Conflict::Rename,
        })
        .unwrap();
    }
    assert!(burst.take(&q).unwrap().is_none());
    q.drain(2).unwrap();
    assert_eq!(burst.take(&q).unwrap().unwrap().done, 5);
    assert!(burst.take(&q).unwrap().is_none());
}

#[test]
fn legacy_dedupe_foreign_key_migrates_and_rule_deletion_expires_only_that_rule() {
    let d = tempfile::tempdir().unwrap();
    let db = d.path().join("queue.db");
    let source = d.path().join("a.png");
    image::DynamicImage::new_rgb8(2, 2).save(&source).unwrap();
    let r = Request {
        inputs: vec![source],
        to: Format::Webp,
        output_dir: d.path().join("out"),
        options: Options::default(),
        conflict: Conflict::Rename,
    };
    let q = Queue::open(&db).unwrap();
    let first = q.enqueue_once("1:hash", &r).unwrap().unwrap();
    q.drain(1).unwrap();
    drop(q);
    let conn = rusqlite::Connection::open(&db).unwrap();
    conn.execute_batch("ALTER TABLE automation_keys RENAME TO saved_keys;CREATE TABLE automation_keys(key TEXT PRIMARY KEY,job_id INTEGER NOT NULL REFERENCES jobs(id));INSERT INTO automation_keys SELECT * FROM saved_keys;DROP TABLE saved_keys;UPDATE jobs SET updated_at=1;").unwrap();
    drop(conn);
    let q = Queue::open(&db).unwrap();
    assert!(q.enqueue_once("1:hash", &r).unwrap().is_none());
    let next = q.enqueue_once("2:hash", &r).unwrap().unwrap();
    assert!(next > first, "retention must not reuse historical job ids");
    q.forget_automation_rule(1).unwrap();
    assert!(q.enqueue_once("1:hash", &r).unwrap().is_some());
    assert!(q.enqueue_once("2:hash", &r).unwrap().is_none());
}
