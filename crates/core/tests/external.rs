mod support;
use convertine_core::{Error, external::*};
use std::{ffi::OsString, fs, sync::atomic::AtomicBool, time::Duration};

fn helper(mode: &str) -> ProcessSpec {
    let mut s = ProcessSpec::new(std::env::current_exe().unwrap());
    s.args = ["--exact", "process_helper", "--nocapture"]
        .map(OsString::from)
        .into();
    s.env.push(("CONVERTINE_TEST_HELPER".into(), mode.into()));
    s.timeout = Duration::from_secs(3);
    s
}

#[test]
fn managed_resolution_precedes_path_and_missing_is_explicit() {
    let d = tempfile::tempdir().unwrap();
    let managed = d.path().join("ffmpeg/bin");
    fs::create_dir_all(&managed).unwrap();
    fs::write(managed.join("ffmpeg.exe"), b"fixture").unwrap();
    let m = EngineManager::new(d.path().into());
    assert_eq!(
        m.resolve(EngineId::Ffmpeg).unwrap(),
        Some(fs::canonicalize(managed.join("ffmpeg.exe")).unwrap())
    );
    assert!(m.resolve_in(EngineId::Pandoc, &[]).unwrap().is_none());
    assert!(
        m.require_in(EngineId::Pandoc, &[])
            .unwrap_err()
            .to_string()
            .contains("Pandoc")
    );
    assert!(
        !d.path().join("probe-cache.json").exists(),
        "construction must be lazy"
    );
}

#[test]
fn engine_inventory_is_on_demand_and_version_probes_are_cached() {
    let d = tempfile::tempdir().unwrap();
    let m = EngineManager::new(d.path().into());
    assert!(!d.path().join("probe-cache.json").exists());
    let reports = m.inventory(&AtomicBool::new(false)).unwrap();
    assert_eq!(reports.len(), 7);
    // Every engine the app sets up by itself can be installed from the
    // inventory too; FFprobe arrives with FFmpeg.
    for engine in AUTO_ENGINES {
        assert!(
            reports
                .iter()
                .any(|r| r.id == engine && r.install_available),
            "{engine:?} must have a managed install"
        );
    }
    assert!(
        reports
            .iter()
            .all(|r| r.id != EngineId::Ffprobe || !r.install_available)
    );
    let ff = reports.iter().find(|r| r.id == EngineId::Ffmpeg).unwrap();
    if ff.path.is_some() {
        assert!(
            ff.version
                .as_ref()
                .is_some_and(|s| s.starts_with("ffmpeg version"))
        );
        assert!(!ff.cached);
        let again = m.inventory(&AtomicBool::new(false)).unwrap();
        assert!(
            again
                .iter()
                .find(|r| r.id == EngineId::Ffmpeg)
                .unwrap()
                .cached
        );
    } else {
        eprintln!(
            "SKIP FFmpeg version integration: executable absent; missing inventory still verified"
        );
    }
    let lo = reports
        .iter()
        .find(|r| r.id == EngineId::Libreoffice)
        .unwrap();
    assert!(!lo.official_url.is_empty());
}

#[test]
fn process_argv_is_literal_and_stderr_is_reported() {
    let mut s = helper("argv");
    let literal = "-çalışma 文件 $(touch hacked); & echo nope";
    s.args.extend(["--skip".into(), literal.into()]);
    let out = run_process(&s, &AtomicBool::new(false), &|_| {}).unwrap();
    assert!(String::from_utf8(out.stdout).unwrap().contains(literal));
    let error = run_process(&helper("fail"), &AtomicBool::new(false), &|_| {}).unwrap_err();
    assert!(error.to_string().contains("specific-engine-diagnostic"));
    assert!(
        error.to_string().contains("42"),
        "exit status missing from engine diagnostic"
    );
}

#[test]
fn timeout_and_output_limits_are_enforced() {
    let mut s = helper("sleep");
    s.timeout = Duration::from_millis(150);
    assert!(matches!(
        run_process(&s, &AtomicBool::new(false), &|_| {}),
        Err(Error::Limit(_))
    ));
    let mut s = helper("flood");
    s.output_limit = 2048;
    assert!(matches!(
        run_process(&s, &AtomicBool::new(false), &|_| {}),
        Err(Error::Limit(_))
    ));
}

#[test]
fn cancellation_terminates_the_entire_process_tree() {
    let d = tempfile::tempdir().unwrap();
    let marker = d.path().join("heartbeat.txt");
    let mut s = helper("tree");
    s.env
        .push(("CONVERTINE_TEST_MARKER".into(), marker.as_os_str().into()));
    let cancel = AtomicBool::new(false);
    std::thread::scope(|scope| {
        scope.spawn(|| {
            for _ in 0..100 {
                if marker.exists() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            assert!(marker.exists(), "grandchild never ran");
            cancel.store(true, std::sync::atomic::Ordering::Release);
        });
        assert!(matches!(
            run_process(&s, &cancel, &|_| {}),
            Err(Error::Cancelled)
        ));
    });
    let n = fs::metadata(&marker).unwrap().len();
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(
        fs::metadata(marker).unwrap().len(),
        n,
        "grandchild survived Job Object close"
    );
}

#[test]
fn process_helper() {
    let Ok(mode) = std::env::var("CONVERTINE_TEST_HELPER") else {
        return;
    };
    match mode.as_str() {
        "argv" => println!("{:?}", std::env::args().collect::<Vec<_>>()),
        "fail" => {
            eprintln!("specific-engine-diagnostic");
            std::process::exit(42);
        }
        "flood" => {
            for _ in 0..5000 {
                println!("{}", "x".repeat(1024));
            }
        }
        "tree" => {
            let mut child = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "process_helper", "--nocapture"])
                .env("CONVERTINE_TEST_HELPER", "heartbeat")
                .spawn()
                .unwrap();
            let _ = child.wait();
        }
        "heartbeat" => {
            use std::io::Write;
            let mut f = fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(std::env::var_os("CONVERTINE_TEST_MARKER").unwrap())
                .unwrap();
            loop {
                f.write_all(b"x").unwrap();
                f.flush().unwrap();
                std::thread::sleep(Duration::from_millis(10));
            }
        }
        _ => std::thread::sleep(Duration::from_secs(10)),
    }
}
