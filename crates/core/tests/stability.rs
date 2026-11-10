mod support;
use convertine_core::*;
use std::{
    fs,
    sync::atomic::AtomicBool,
    time::{Duration, Instant},
};
#[test]
fn corrupt_inputs_per_category_return_clean_errors_without_outputs() {
    let d = tempfile::tempdir().unwrap();
    for (name, data, to) in [
        (
            "çalışma.png",
            b"\x89PNG\r\n\x1a\ninvalid".as_slice(),
            Format::Webp,
        ),
        ("文件.jpg", b"\xff\xd8\xffinvalid", Format::Png),
        ("ç.pdf", b"%PDF-1.7 corrupt", Format::Png),
        ("ç.zip", b"PK\x03\x04invalid", Format::SevenZ),
        ("ç.csv", b"a,b\n1,2,3\n", Format::Xlsx),
        ("ç.json", b"{invalid", Format::Yaml),
        ("ç.docx", b"PK\x03\x04invalid", Format::Pdf),
        ("ç.wav", b"RIFFinvalidWAVE", Format::Flac),
    ] {
        let input = d.path().join(name);
        fs::write(&input, data).unwrap();
        let output = d.path().join(name.replace('.', "_"));
        let req = Request {
            inputs: vec![input],
            to,
            output_dir: output.clone(),
            options: Options::default(),
            conflict: Conflict::Rename,
        };
        assert!(convert(&req, &AtomicBool::new(false)).is_err(), "{name}");
        if output.exists() {
            assert!(
                fs::read_dir(output).unwrap().next().is_none(),
                "partial for {name}"
            );
        }
    }
}
#[test]
fn crash_helper() {
    let Some(db) = std::env::var_os("CONVERTINE_CRASH_DB") else {
        return;
    };
    let db = std::path::PathBuf::from(db);
    let d = db.parent().unwrap();
    let q = Queue::open(&db).unwrap();
    let req = Request {
        inputs: vec![d.join("çalışma 文件.png")],
        to: Format::Webp,
        output_dir: d.join("out"),
        options: Options::default(),
        conflict: Conflict::Rename,
    };
    let id = q.enqueue(&req).unwrap();
    let conn = rusqlite::Connection::open(&db).unwrap();
    conn.execute("UPDATE jobs SET state='running' WHERE id=?1", [id])
        .unwrap();
    conn.execute("UPDATE items SET state='running' WHERE job_id=?1", [id])
        .unwrap();
    let stage = staging::FileStage::new(&req.output_dir).unwrap();
    fs::write(stage.path(), b"incomplete").unwrap();
    fs::File::options()
        .write(true)
        .open(stage.path())
        .unwrap()
        .set_modified(std::time::UNIX_EPOCH)
        .unwrap();
    fs::write(d.join("ready"), b"running").unwrap();
    loop {
        std::hint::black_box(&stage);
        std::thread::park_timeout(Duration::from_secs(1));
    }
}
#[test]
fn killed_process_recovers_running_job_and_removes_its_stale_partial() {
    let d = tempfile::tempdir().unwrap();
    let input = d.path().join("çalışma 文件.png");
    image::DynamicImage::new_rgb8(16, 12).save(&input).unwrap();
    let before = fs::read(&input).unwrap();
    let db = d.path().join("queue.db");
    let mut child = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "crash_helper", "--nocapture"])
        .env("CONVERTINE_CRASH_DB", &db)
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    while !d.path().join("ready").exists() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
    }
    child.kill().unwrap();
    child.wait().unwrap();
    assert!(d.path().join("ready").exists());
    let q = Queue::open(&db).unwrap();
    assert_eq!(q.list().unwrap()[0].state, "queued");
    q.drain_with_cancel(2, &AtomicBool::new(false)).unwrap();
    assert_eq!(q.list().unwrap()[0].state, "done");
    assert_eq!(fs::read(input).unwrap(), before);
    for f in fs::read_dir(d.path().join("out")).unwrap() {
        let p = f.unwrap().path();
        assert_eq!(p.extension().unwrap(), "webp");
        image::open(p).unwrap();
    }
}
