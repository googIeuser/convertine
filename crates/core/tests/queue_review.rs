mod support;
use convertine_core::*;
use std::{fs, sync::atomic::AtomicBool};
#[test]
fn new_same_named_file_is_not_permanently_an_output() {
    let d = tempfile::tempdir().unwrap();
    let source = d.path().join("a.png");
    image::DynamicImage::new_rgb8(2, 2).save(&source).unwrap();
    let q = Queue::open(&d.path().join("queue.db")).unwrap();
    q.enqueue(&Request {
        inputs: vec![source],
        to: Format::Webp,
        output_dir: d.path().join("out"),
        options: Options::default(),
        conflict: Conflict::Rename,
    })
    .unwrap();
    q.drain_with_cancel(1, &AtomicBool::new(false)).unwrap();
    let output = q.list().unwrap()[0].result.as_ref().unwrap().output.clone();
    assert!(q.is_output(&output).unwrap());
    fs::write(&output, b"new content at same path").unwrap();
    assert!(!q.is_output(&output).unwrap());
    fs::remove_file(&output).unwrap();
    assert!(!q.is_output(&output).unwrap());
}
#[test]
fn startup_does_not_clean_terminal_output_directories() {
    let d = tempfile::tempdir().unwrap();
    let db = d.path().join("db");
    let q = Queue::open(&db).unwrap();
    let req = Request {
        inputs: vec![d.path().join("missing.png")],
        to: Format::Png,
        output_dir: d.path().into(),
        options: Options::default(),
        conflict: Conflict::Rename,
    };
    let id = q.enqueue(&req).unwrap();
    q.action(id, "cancel").unwrap();
    drop(q);
    let partial = d.path().join(".convertine-Ab1234.partial");
    fs::write(&partial, b"stale").unwrap();
    fs::File::options()
        .write(true)
        .open(&partial)
        .unwrap()
        .set_modified(std::time::SystemTime::UNIX_EPOCH)
        .unwrap();
    let _q = Queue::open(&db).unwrap();
    assert!(partial.exists());
}

#[test]
fn default_retention_prunes_old_terminal_jobs_safely() {
    let d = tempfile::tempdir().unwrap();
    let db = d.path().join("db");
    drop(Queue::open(&db).unwrap());
    let conn = rusqlite::Connection::open(&db).unwrap();
    let columns: Vec<String> = conn
        .prepare("PRAGMA table_info(jobs)")
        .unwrap()
        .query_map([], |r| r.get(1))
        .unwrap()
        .map(|r| r.unwrap())
        .collect();
    if !columns.iter().any(|c| c == "updated_at") {
        conn.execute(
            "ALTER TABLE jobs ADD COLUMN updated_at INTEGER DEFAULT 0",
            [],
        )
        .unwrap();
    }
    let req = serde_json::to_string(&Request {
        inputs: vec![d.path().join("missing")],
        to: Format::Png,
        output_dir: d.path().into(),
        options: Options::default(),
        conflict: Conflict::Rename,
    })
    .unwrap();
    conn.execute(
        "INSERT INTO jobs(state,request,updated_at) VALUES('done',?1,unixepoch()-100*86400)",
        [req],
    )
    .unwrap();
    drop(conn);
    let q = Queue::open(&db).unwrap();
    assert_eq!(q.page(QueueView::All, 0, 10).unwrap().total, 0);
}

#[test]
fn unknown_legacy_history_timestamp_is_not_deleted_on_upgrade() {
    let d = tempfile::tempdir().unwrap();
    let db = d.path().join("db");
    drop(Queue::open(&db).unwrap());
    let conn = rusqlite::Connection::open(&db).unwrap();
    conn.execute(
        "INSERT INTO jobs(state,request) VALUES('done',?1)",
        [serde_json::to_string(&Request {
            inputs: vec![d.path().join("missing")],
            to: Format::Png,
            output_dir: d.path().into(),
            options: Options::default(),
            conflict: Conflict::Rename,
        })
        .unwrap()],
    )
    .unwrap();
    drop(conn);
    let q = Queue::open(&db).unwrap();
    assert_eq!(q.page(QueueView::All, 0, 10).unwrap().total, 1);
}

#[test]
fn hundred_thousand_historical_jobs_open_without_inspecting_their_requests() {
    let d = tempfile::tempdir().unwrap();
    let db = d.path().join("history.db");
    drop(Queue::open(&db).unwrap());
    let mut conn = rusqlite::Connection::open(&db).unwrap();
    let tx = conn.transaction().unwrap();
    {
        let mut insert=tx.prepare("INSERT INTO jobs(state,request,created_at,updated_at) VALUES('done','not valid request json',unixepoch(),unixepoch())").unwrap();
        for _ in 0..100000 {
            insert.execute([]).unwrap();
        }
    }
    tx.commit().unwrap();
    drop(conn);
    let start = std::time::Instant::now();
    let _queue = Queue::open(&db).unwrap();
    let elapsed = start.elapsed();
    println!("100k history startup/prune: {elapsed:?}");
    assert!(elapsed < std::time::Duration::from_secs(10));
    let conn = rusqlite::Connection::open(&db).unwrap();
    assert_eq!(
        conn.query_row("SELECT count(*) FROM jobs", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        20000
    );
}

#[test]
fn cancelling_an_old_pending_job_starts_its_retention_clock_now() {
    let d = tempfile::tempdir().unwrap();
    let db = d.path().join("queue.db");
    let q = Queue::open(&db).unwrap();
    let id = q
        .enqueue(&Request {
            inputs: vec![d.path().join("missing.png")],
            to: Format::Png,
            output_dir: d.path().join("out"),
            options: Options::default(),
            conflict: Conflict::Rename,
        })
        .unwrap();
    let conn = rusqlite::Connection::open(db).unwrap();
    conn.execute(
        "UPDATE jobs SET updated_at=unixepoch()-100*86400 WHERE id=?1",
        [id],
    )
    .unwrap();
    q.action(id, "cancel").unwrap();
    assert_eq!(q.prune(Retention::default()).unwrap(), 0);
}

#[test]
fn partial_cleanup_keeps_a_completed_jobs_source_in_an_active_output_folder() {
    let d = tempfile::tempdir().unwrap();
    let source = d.path().join(".convertine-Ab1234.partial");
    let image = image::DynamicImage::new_rgb8(3, 3);
    let mut encoded = std::io::Cursor::new(Vec::new());
    image
        .write_to(&mut encoded, image::ImageFormat::Png)
        .unwrap();
    fs::write(&source, encoded.into_inner()).unwrap();
    fs::File::options()
        .write(true)
        .open(&source)
        .unwrap()
        .set_modified(std::time::UNIX_EPOCH)
        .unwrap();
    let db = d.path().join("queue.db");
    let q = Queue::open(&db).unwrap();
    q.enqueue(&Request {
        inputs: vec![source.clone()],
        to: Format::Webp,
        output_dir: d.path().into(),
        options: Options::default(),
        conflict: Conflict::Rename,
    })
    .unwrap();
    q.drain_with_cancel(1, &AtomicBool::new(false)).unwrap();
    q.enqueue(&Request {
        inputs: vec![d.path().join("missing.png")],
        to: Format::Webp,
        output_dir: d.path().into(),
        options: Options::default(),
        conflict: Conflict::Rename,
    })
    .unwrap();
    drop(q);
    let _q = Queue::open(&db).unwrap();
    assert!(source.exists(), "cleanup deleted a historical source");
}

#[test]
fn fresh_crash_partials_are_rechecked_after_the_job_becomes_terminal() {
    let d = tempfile::tempdir().unwrap();
    let db = d.path().join("queue.db");
    let q = Queue::open(&db).unwrap();
    let id = q
        .enqueue(&Request {
            inputs: vec![d.path().join("missing.png")],
            to: Format::Png,
            output_dir: d.path().into(),
            options: Options::default(),
            conflict: Conflict::Rename,
        })
        .unwrap();
    drop(q);
    let partial = d.path().join(".convertine-Aa1234.partial");
    fs::write(&partial, b"incomplete").unwrap();
    let q = Queue::open(&db).unwrap();
    assert!(partial.exists());
    q.action(id, "cancel").unwrap();
    drop(q);
    fs::File::options()
        .write(true)
        .open(&partial)
        .unwrap()
        .set_modified(std::time::UNIX_EPOCH)
        .unwrap();
    let _q = Queue::open(&db).unwrap();
    assert!(
        !partial.exists(),
        "fresh crash partial was forgotten after its job finished"
    );
}
