//! Own test binary: it holds the process-wide CPU budget, which would stall
//! conversions in other test files sharing a process.
use convertine_core::*;
use std::{sync::atomic::AtomicBool, time::Duration};

#[test]
fn preview_and_analysis_do_not_wait_for_cores_held_by_a_conversion() {
    let d = tempfile::tempdir().unwrap();
    let png = d.path().join("x.png");
    image::RgbImage::from_pixel(32, 16, image::Rgb([10, 20, 30]))
        .save(&png)
        .unwrap();
    // A lone queued conversion leases every core of the shared budget.
    let lease = system_thread_budget()
        .acquire(1, &AtomicBool::new(false))
        .unwrap();
    let root = d.path().to_path_buf();
    let (send, recv) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let cache = preview::PreviewCache::new(root.join("cache"), 64 << 20, 100).unwrap();
        let manager = external::EngineManager::new(root.join("engines"));
        let input = root.join("x.png");
        let preview = cache
            .get(&input, &manager, &AtomicBool::new(false))
            .map(|p| p.thumbnail.is_some())
            .map_err(|e| e.to_string());
        let analysis = analysis::analyze(&input, &AtomicBool::new(false))
            .map(|_| ())
            .map_err(|e| e.to_string());
        let _ = send.send((preview, analysis));
    });
    let (preview, analysis) = recv
        .recv_timeout(Duration::from_secs(30))
        .expect("interactive work waited for cores held by a running conversion");
    assert_eq!(preview, Ok(true));
    assert_eq!(analysis, Ok(()));
    drop(lease);
}
