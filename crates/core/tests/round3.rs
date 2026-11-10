mod support;
use convertine_core::*;
use std::{
    fs,
    sync::atomic::AtomicBool,
    time::{Duration, SystemTime},
};
#[test]
fn cleanup_preserves_recent_and_locked_partials() {
    let d = tempfile::tempdir().unwrap();
    let source = d.path().join("image.png");
    image::DynamicImage::new_rgb8(2, 2).save(&source).unwrap();
    let db = d.path().join("queue.sqlite");
    let q = Queue::open(&db).unwrap();
    q.enqueue(&Request {
        inputs: vec![source],
        to: Format::Jxl,
        output_dir: d.path().into(),
        options: Options::default(),
        conflict: Conflict::Rename,
    })
    .unwrap();
    drop(q);
    let fresh = d.path().join(format!("{TEMP_PREFIX}Fresh1.partial"));
    fs::write(&fresh, b"fresh writer").unwrap();
    let stale = d.path().join(format!("{TEMP_PREFIX}Stale1.partial"));
    fs::write(&stale, b"stale crash").unwrap();
    let locked = d.path().join(format!("{TEMP_PREFIX}Locked.partial"));
    let f = fs::OpenOptions::new()
        .create(true)
        .truncate(true)
        .read(true)
        .write(true)
        .open(&locked)
        .unwrap();
    fs2::FileExt::lock_exclusive(&f).unwrap();
    let old = fs::FileTimes::new().set_modified(SystemTime::now() - Duration::from_secs(11 * 60));
    fs::File::options()
        .write(true)
        .open(&stale)
        .unwrap()
        .set_times(old)
        .unwrap();
    f.set_times(old).unwrap();
    let q = Queue::open(&db).unwrap();
    assert!(fresh.exists(), "recent CLI partial deleted");
    assert!(locked.exists(), "locked CLI partial deleted");
    assert!(!stale.exists());
    drop(q);
    drop(f);
    let _q = Queue::open(&db).unwrap();
    assert!(!locked.exists());
    assert!(fresh.exists());
}
#[test]
fn cpu_budget_does_not_oversubscribe_when_concurrency_changes() {
    let budget = ThreadBudget::new(8).unwrap();
    assert_eq!(budget.threads_per_job(1).unwrap(), 8);
    assert_eq!(budget.threads_per_job(3).unwrap(), 2);
    std::thread::scope(|scope| {
        let lease = budget.acquire(1, &AtomicBool::new(false)).unwrap();
        assert_eq!(lease.threads(), 8);
        let (send, recv) = std::sync::mpsc::channel();
        let b = &budget;
        let worker = scope.spawn(move || {
            let lease = b.acquire(2, &AtomicBool::new(false)).unwrap();
            send.send(lease.threads()).unwrap();
        });
        assert!(recv.recv_timeout(Duration::from_millis(40)).is_err());
        drop(lease);
        assert_eq!(recv.recv_timeout(Duration::from_secs(2)).unwrap(), 4);
        worker.join().unwrap();
    });
    assert!(budget.acquire(1, &AtomicBool::new(true)).is_err());
    assert!(ThreadBudget::new(0).is_err());
}
#[test]
fn lossless_pixel_compare_keeps_native_precision_and_alpha() {
    use image::{DynamicImage, ImageBuffer, Rgb, Rgba};
    let a = DynamicImage::ImageRgb8(ImageBuffer::from_pixel(3, 2, Rgb([17, 83, 201])));
    let b = DynamicImage::ImageRgba16(ImageBuffer::from_pixel(
        3,
        2,
        Rgba([17 * 257, 83 * 257, 201 * 257, 65535]),
    ));
    assert!(pixels_equal(&a, &b));
    let mut different = b.clone();
    if let DynamicImage::ImageRgba16(p) = &mut different {
        p.get_pixel_mut(1, 0)[0] += 1;
    }
    assert!(!pixels_equal(&a, &different));
    let hidden_a = DynamicImage::ImageRgba8(ImageBuffer::from_pixel(1, 1, Rgba([1, 2, 3, 0])));
    let hidden_b = DynamicImage::ImageRgba8(ImageBuffer::from_pixel(1, 1, Rgba([2, 2, 3, 0])));
    assert!(!pixels_equal(&hidden_a, &hidden_b));
}
