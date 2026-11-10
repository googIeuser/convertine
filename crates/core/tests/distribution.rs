mod support;
use convertine_core::{distribution::*, *};
#[test]
fn portable_cli_shares_the_desktop_data_directory() {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join("portable.flag"), []).unwrap();
    std::fs::create_dir(d.path().join("cli")).unwrap();
    let p = AppPaths::for_executable(&d.path().join("cli/convertine.exe"), &d.path().join("user"))
        .unwrap();
    assert!(p.portable);
    assert_eq!(p.data, d.path().join("data"));
}
#[test]
fn report_manifest_is_json_after_redaction_and_spaces_are_removed() {
    let d = tempfile::tempdir().unwrap();
    let logs = d.path().join("logs");
    std::fs::create_dir(&logs).unwrap();
    std::fs::write(
        logs.join("convertine.log"),
        "error C:\\Users\\Private Person\\secret.png\n",
    )
    .unwrap();
    let out = d.path().join("report.zip");
    build_report(
        &logs,
        &out,
        false,
        &serde_json::json!({"path":r"C:\Users\Private Person\engine.exe"}),
    )
    .unwrap();
    let mut zip = zip::ZipArchive::new(std::fs::File::open(out).unwrap()).unwrap();
    use std::io::Read;
    let mut json = String::new();
    zip.by_name("system.json")
        .unwrap()
        .read_to_string(&mut json)
        .unwrap();
    serde_json::from_str::<serde_json::Value>(&json).unwrap();
    let mut log = String::new();
    zip.by_name("logs/0.log")
        .unwrap()
        .read_to_string(&mut log)
        .unwrap();
    assert!(!log.contains("Private") && !log.contains("Person"));
}
#[test]
fn portable_paths_are_next_to_exe_and_never_use_user_data() {
    let d = tempfile::tempdir().unwrap();
    let exe = d.path().join("convertine.exe");
    std::fs::write(&exe, []).unwrap();
    std::fs::write(d.path().join("portable.flag"), []).unwrap();
    let paths = AppPaths::for_executable(&exe, &d.path().join("user")).unwrap();
    assert!(paths.portable);
    assert_eq!(paths.data, d.path().join("data"));
    assert!(!d.path().join("user").exists());
}
#[test]
fn report_redacts_paths_and_never_reads_input_files() {
    let d = tempfile::tempdir().unwrap();
    let logs = d.path().join("logs");
    std::fs::create_dir(&logs).unwrap();
    std::fs::write(
        logs.join("convertine.log"),
        r"error C:\Users\private\secret.png /home/private/test.png",
    )
    .unwrap();
    let out = d.path().join("report.zip");
    build_report(
        &logs,
        &out,
        false,
        &serde_json::json!({"path":r"C:\Users\private\ffmpeg.exe","version":"9"}),
    )
    .unwrap();
    let f = std::fs::File::open(out).unwrap();
    let mut zip = zip::ZipArchive::new(f).unwrap();
    use std::io::Read;
    let mut all = String::new();
    for i in 0..zip.len() {
        zip.by_index(i).unwrap().read_to_string(&mut all).unwrap();
    }
    assert!(!all.contains("private"), "{all}");
    assert!(all.contains("9"));
}
#[test]
fn preferences_validate_and_round_trip() {
    let d = tempfile::tempdir().unwrap();
    let store = profiles::ProfileStore::open(&d.path().join("settings.db")).unwrap();
    let mut p = Preferences {
        language: "en".into(),
        memory_mib: 2048,
        ..Preferences::default()
    };
    store.save_preferences(&p).unwrap();
    assert_eq!(store.preferences().unwrap().language, "en");
    p.jobs = 0;
    assert!(store.save_preferences(&p).is_err());
}
#[test]
fn update_response_only_accepts_our_https_release_page() {
    assert!(release_from_json(r#"{"tag_name":"v1.0","html_url":"https://github.com/googIeuser/convertine/releases/tag/v1.0"}"#).is_ok());
    assert!(
        release_from_json(r#"{"tag_name":"v1.0","html_url":"https://evil.invalid/release"}"#)
            .is_err()
    );
}

#[test]
fn log_rotation_is_size_bounded() {
    use std::io::Write;
    let d = tempfile::tempdir().unwrap();
    let mut log = RollingLog::new(d.path(), 64).unwrap();
    for _ in 0..20 {
        log.write_all(&[b'x'; 40]).unwrap();
    }
    assert_eq!(std::fs::read_dir(d.path()).unwrap().count(), 4);
    for f in std::fs::read_dir(d.path()).unwrap() {
        assert!(f.unwrap().metadata().unwrap().len() <= 64);
    }
}
#[test]
fn batch_folder_structure_stays_beneath_output() {
    let d = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(d.path().join("source/a/b")).unwrap();
    let input = d.path().join("source/a/b/çalışma.txt");
    std::fs::write(&input, "data").unwrap();
    let output = d.path().join("out");
    assert_eq!(
        batch_output(&d.path().join("source"), &input, &output, true).unwrap(),
        output.join("a/b")
    );
    assert!(
        batch_output(
            &d.path().join("source/a/b"),
            &d.path().join("portable.flag"),
            &output,
            true
        )
        .is_err()
    );
}

#[test]
fn reports_only_read_owned_log_names_and_tolerate_a_split_utf8_tail() {
    let d = tempfile::tempdir().unwrap();
    let logs = d.path().join("logs");
    std::fs::create_dir(&logs).unwrap();
    std::fs::write(logs.join("convertine.log"), b"ok\n").unwrap();
    std::fs::write(
        logs.join("convertine.log-private.txt"),
        b"private file contents",
    )
    .unwrap();
    let out = d.path().join("report.zip");
    build_report(&logs, &out, false, &serde_json::json!({})).unwrap();
    let zip = zip::ZipArchive::new(std::fs::File::open(&out).unwrap()).unwrap();
    assert_eq!(zip.len(), 2);
    drop(zip);
    std::fs::write(logs.join("convertine.log"), [0xe6, 0x96]).unwrap();
    assert!(
        build_report(
            &logs,
            &d.path().join("utf8.zip"),
            false,
            &serde_json::json!({})
        )
        .is_ok()
    );
}

#[test]
fn appearance_save_does_not_touch_an_unavailable_scratch_folder() {
    let d = tempfile::tempdir().unwrap();
    let blocked = d.path().join("offline-drive");
    std::fs::write(&blocked, b"not a directory").unwrap();
    let store = profiles::ProfileStore::open(&d.path().join("settings.db")).unwrap();
    let p = Preferences {
        temp_dir: Some(blocked.join("scratch")),
        ..Preferences::default()
    };
    store.save_preferences(&p).unwrap();
    assert!(p.apply_runtime().is_err());
    let saved = store
        .appearance_set(&AppearancePatch {
            theme: Some("light".into()),
            accent: Some("#3F6EE8".into()),
            jobs: Some(1),
            language: Some("tr".into()),
        })
        .unwrap();
    assert_eq!(saved.theme, "light");
    assert_eq!(saved.language, "tr");
    assert_eq!(saved.temp_dir, p.temp_dir);
    assert_eq!(store.preferences().unwrap().accent, "#3F6EE8");
    assert!(
        store
            .appearance_set(&AppearancePatch {
                accent: Some("orange".into()),
                ..Default::default()
            })
            .is_err()
    );
    assert_eq!(store.preferences().unwrap().accent, "#3F6EE8");
}
#[test]
fn stored_preferences_return_success_with_warnings_when_followups_fail() {
    let d = tempfile::tempdir().unwrap();
    let store = profiles::ProfileStore::open(&d.path().join("settings.db")).unwrap();
    let p = Preferences {
        theme: "light".into(),
        ..Preferences::default()
    };
    let saved = store
        .save_preferences_with_warnings(&p, |result| {
            result.follow_up("Explorer menu update failed", Err::<(), _>("denied"));
            result.follow_up("History cleanup failed", Err::<(), _>("busy"));
            result.follow_up("Tray language update failed", Err::<(), _>("unavailable"));
        })
        .unwrap();
    assert_eq!(saved.preferences.theme, "light");
    assert_eq!(store.preferences().unwrap().theme, "light");
    assert_eq!(
        saved.warnings,
        vec![
            "Explorer menu update failed: denied",
            "History cleanup failed: busy",
            "Tray language update failed: unavailable"
        ]
    );
    let invalid = Preferences { jobs: 0, ..p };
    let failed = store
        .save_preferences_with_warnings(&invalid, |_| panic!("must not run after failed persist"));
    assert!(failed.is_err());
    assert_eq!(store.preferences().unwrap().theme, "light");
}
