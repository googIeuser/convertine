mod support;
use convertine_core::*;
#[test]
fn grouped_enqueue_protects_all_selected_sources_from_overwrite() {
    let d = tempfile::tempdir().unwrap();
    let png = d.path().join("same.png");
    let jpg = d.path().join("same.jpg");
    image::DynamicImage::new_rgb8(8, 8).save(&png).unwrap();
    image::DynamicImage::new_rgb8(8, 8).save(&jpg).unwrap();
    let before = std::fs::read(&jpg).unwrap();
    let q = Queue::open(&d.path().join("safe.sqlite")).unwrap();
    let a = Request {
        inputs: vec![png],
        to: Format::Jpeg,
        output_dir: d.path().into(),
        options: Options::default(),
        conflict: Conflict::Overwrite,
    };
    let b = Request {
        inputs: vec![jpg.clone()],
        to: Format::Png,
        output_dir: d.path().join("back"),
        options: Options::default(),
        conflict: Conflict::Rename,
    };
    assert!(q.enqueue_many(&[a, b]).is_err());
    assert!(q.list().unwrap().is_empty());
    assert_eq!(std::fs::read(jpg).unwrap(), before);
}
#[test]
fn only_one_queue_owner_can_recover_a_database() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("owned.sqlite");
    let q = Queue::open(&path).unwrap();
    assert!(Queue::open(&path).is_err());
    drop(q);
    assert!(Queue::open(&path).is_ok());
}
use std::{sync::Arc, time::Duration};
#[test]
fn recovery_pause_cancel_retry_and_workers() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("x.png");
    image::DynamicImage::new_rgb8(11, 9).save(&p).unwrap();
    let db = d.path().join("queue.db");
    let q = Queue::open(&db).unwrap();
    let req = Request {
        inputs: vec![p],
        to: Format::Webp,
        output_dir: d.path().join("out"),
        options: Options::default(),
        conflict: Conflict::Rename,
    };
    let id = q.enqueue(&req).unwrap();
    q.action(id, "pause").unwrap();
    assert_eq!(q.list().unwrap()[0].state, "paused");
    q.action(id, "resume").unwrap();
    // Simulate process death after a claim, then reopen the database.
    let c = rusqlite::Connection::open(&db).unwrap();
    c.execute("UPDATE jobs SET state='running'", []).unwrap();
    drop(c);
    drop(q);
    let q = Arc::new(Queue::open(&db).unwrap());
    assert_eq!(q.list().unwrap()[0].state, "queued");
    for _ in 0..23 {
        q.enqueue(&req).unwrap();
    }
    q.drain(3).unwrap();
    assert!(q.list().unwrap().iter().all(|j| j.state == "done"));
    let id = q.enqueue(&req).unwrap();
    q.action(id, "cancel").unwrap();
    assert_eq!(
        q.list().unwrap().iter().find(|j| j.id == id).unwrap().state,
        "cancelled"
    );
    let bad = Request {
        inputs: vec![d.path().join("missing.png")],
        ..req
    };
    let id = q.enqueue(&bad).unwrap();
    q.drain(2).unwrap();
    assert_eq!(
        q.list().unwrap().iter().find(|j| j.id == id).unwrap().state,
        "failed"
    );
    q.action(id, "retry").unwrap();
    let runtime = q.start(2, Arc::new(|| {}));
    std::thread::sleep(Duration::from_millis(200));
    runtime.stop();
}

#[test]
fn running_cancel_cannot_be_retried_until_worker_acknowledges() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("x.png");
    image::DynamicImage::new_rgb8(8, 8).save(&p).unwrap();
    let q = Arc::new(Queue::open(&d.path().join("cancel.db")).unwrap());
    let id = q
        .enqueue(&Request {
            inputs: vec![p],
            to: Format::Jxl,
            output_dir: d.path().join("out"),
            options: Options::default(),
            conflict: Conflict::Rename,
        })
        .unwrap();
    let checked = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let q2 = q.clone();
    let checked2 = checked.clone();
    let runtime = q.start(
        1,
        Arc::new(move || {
            if q2
                .list()
                .unwrap()
                .iter()
                .any(|j| j.id == id && j.state == "running")
                && !checked2.swap(true, std::sync::atomic::Ordering::SeqCst)
            {
                q2.action(id, "cancel").unwrap();
                assert!(q2.action(id, "retry").is_err());
            }
        }),
    );
    for _ in 0..100 {
        if q.list().unwrap()[0].state == "cancelled" {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    runtime.stop();
    assert!(checked.load(std::sync::atomic::Ordering::SeqCst));
    assert_eq!(q.list().unwrap()[0].state, "cancelled");
}

#[test]
fn batch_overwrite_rejects_duplicate_destinations() {
    let d = tempfile::tempdir().unwrap();
    let q = Queue::open(&d.path().join("q.sqlite")).unwrap();
    let requests = ["photo.png", "photo.jpg"].map(|name| Request {
        inputs: vec![d.path().join(name)],
        to: Format::Jxl,
        output_dir: d.path().join("out"),
        options: Options::default(),
        conflict: Conflict::Overwrite,
    });
    assert!(q.enqueue_many(&requests).is_err());
    assert!(q.list().unwrap().is_empty());
}
#[test]
fn output_stamp_failure_cannot_strand_running_job() {
    let d = tempfile::tempdir().unwrap();
    let db = d.path().join("q.sqlite");
    let input = d.path().join("in.png");
    image::DynamicImage::new_rgb8(4, 4).save(&input).unwrap();
    let q = Queue::open(&db).unwrap();
    rusqlite::Connection::open(&db).unwrap().execute_batch("CREATE TRIGGER deny_stamp BEFORE INSERT ON job_outputs BEGIN SELECT RAISE(FAIL,'stamp unavailable'); END;").unwrap();
    q.enqueue(&Request {
        inputs: vec![input],
        to: Format::Webp,
        output_dir: d.path().join("out"),
        options: Options::default(),
        conflict: Conflict::Rename,
    })
    .unwrap();
    let drained = q.drain(1);
    assert!(drained.is_ok(), "{drained:?}");
    assert_eq!(q.list().unwrap()[0].state, "done");
}

#[test]
fn item_update_failure_cannot_rollback_terminal_job() {
    let d = tempfile::tempdir().unwrap();
    let db = d.path().join("q.sqlite");
    let p = d.path().join("x.png");
    image::DynamicImage::new_rgb8(2, 2).save(&p).unwrap();
    let q = Queue::open(&db).unwrap();
    q.enqueue(&Request {
        inputs: vec![p],
        to: Format::Webp,
        output_dir: d.path().join("out"),
        options: Options::default(),
        conflict: Conflict::Rename,
    })
    .unwrap();
    rusqlite::Connection::open(&db).unwrap().execute_batch("CREATE TRIGGER deny_items BEFORE UPDATE ON items WHEN NEW.state='done' BEGIN SELECT RAISE(FAIL,'items unavailable'); END;").unwrap();
    let _ = q.drain(1);
    assert_eq!(q.list().unwrap()[0].state, "done");
}

#[test]
fn terminal_transaction_failure_records_failure_instead_of_running() {
    let d = tempfile::tempdir().unwrap();
    let db = d.path().join("q.sqlite");
    let p = d.path().join("x.png");
    image::DynamicImage::new_rgb8(2, 2).save(&p).unwrap();
    let q = Queue::open(&db).unwrap();
    q.enqueue(&Request {
        inputs: vec![p],
        to: Format::Webp,
        output_dir: d.path().join("out"),
        options: Options::default(),
        conflict: Conflict::Rename,
    })
    .unwrap();
    rusqlite::Connection::open(&db).unwrap().execute_batch("CREATE TRIGGER deny_done BEFORE UPDATE ON jobs WHEN NEW.state='done' BEGIN SELECT RAISE(ABORT,'terminal transaction unavailable'); END;").unwrap();
    let _ = q.drain(1);
    assert_eq!(q.list().unwrap()[0].state, "failed");
}
