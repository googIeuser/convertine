use convertine_core::{profiles::ProfileStore, *};
use std::sync::Arc;
#[test]
fn usage_is_persistent_deduplicated_clearable_and_retained() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("settings.sqlite");
    let store = ProfileStore::open(&path).unwrap();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;
    store
        .record_usage("one", Format::Png, Format::Jpeg, now)
        .unwrap();
    store
        .record_usage("one", Format::Png, Format::Jpeg, now)
        .unwrap();
    store
        .record_usage("two", Format::Png, Format::Jpeg, now - 86400)
        .unwrap();
    store
        .record_usage("old", Format::Csv, Format::Xlsx, now - 100 * 86400)
        .unwrap();
    store
        .prune_usage(Retention {
            days: 90,
            max_terminal: 2,
        })
        .unwrap();
    drop(store);
    let store = ProfileStore::open(&path).unwrap();
    let rows = store.usage().unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].count, 2);
    assert_eq!(rows[0].last_used, now);
    store
        .prune_usage(Retention {
            days: 90,
            max_terminal: 1,
        })
        .unwrap();
    assert_eq!(store.usage().unwrap()[0].count, 1);
    store.clear_usage().unwrap();
    assert!(store.usage().unwrap().is_empty());
}
#[test]
fn only_successful_published_jobs_record_usage_and_latest_failure_keeps_retry_options() {
    let d = tempfile::tempdir().unwrap();
    let store = Arc::new(ProfileStore::open(&d.path().join("settings.sqlite")).unwrap());
    let queue = Queue::open(&d.path().join("queue.sqlite")).unwrap();
    queue.track_usage(store.clone()).unwrap();
    let input = d.path().join("source.png");
    image::DynamicImage::new_rgb8(9, 7).save(&input).unwrap();
    let req = Request {
        inputs: vec![input],
        to: Format::Jpeg,
        output_dir: d.path().join("out"),
        options: Options::default(),
        conflict: Conflict::Rename,
    };
    queue.enqueue(&req).unwrap();
    queue.drain(1).unwrap();
    assert_eq!(store.usage().unwrap()[0].count, 1);
    queue
        .enqueue(&Request {
            conflict: Conflict::Skip,
            ..req.clone()
        })
        .unwrap();
    queue.drain(1).unwrap();
    assert_eq!(store.usage().unwrap()[0].count, 1);
    let id = queue
        .enqueue(&Request {
            inputs: vec![d.path().join("missing.png")],
            ..req.clone()
        })
        .unwrap();
    queue.drain(1).unwrap();
    let cancelled = queue.enqueue(&req).unwrap();
    queue.action(cancelled, "cancel").unwrap();
    assert_eq!(store.usage().unwrap()[0].count, 1);
    let last = queue.last_finished().unwrap().unwrap();
    assert_eq!(last.job.id, id);
    assert_eq!(last.job.state, "failed");
    assert_eq!(last.job.request.options.quality, req.options.quality);
    queue
        .prune(Retention {
            days: 90,
            max_terminal: 1,
        })
        .unwrap();
    assert_eq!(store.usage().unwrap()[0].count, 1);
}

#[test]
fn home_native_choices_exist_and_serialized_archive_format_round_trips() {
    let registry = Registry::default();
    for (source, target) in [
        (Format::Png, Format::Jpeg),
        (Format::Jpeg, Format::Png),
        (Format::Webp, Format::Jpeg),
        (Format::Png, Format::Pdf),
        (Format::Jpeg, Format::Pdf),
        (Format::Webp, Format::Pdf),
        (Format::Jxl, Format::Pdf),
        (Format::Tiff, Format::Pdf),
    ] {
        assert!(
            registry.path(source, target).is_ok(),
            "{source:?} -> {target:?}"
        );
    }
    let serialized = serde_json::to_value(Format::SevenZ).unwrap();
    assert_eq!(
        Format::parse(serialized.as_str().unwrap()).unwrap(),
        Format::SevenZ
    );
}
