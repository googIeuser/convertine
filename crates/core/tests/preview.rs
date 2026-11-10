mod support;
use convertine_core::*;
use std::{fs, sync::atomic::AtomicBool};
#[test]
fn previews_are_real_bounded_lru_and_invalidate_modified_inputs() {
    let d = tempfile::tempdir().unwrap();
    let cache = preview::PreviewCache::new(d.path().join("cache"), 1024 * 1024, 2).unwrap();
    let manager = external::EngineManager::new(d.path().join("engines"));
    let cancel = AtomicBool::new(false);
    let mut outputs = Vec::new();
    for i in 0..3 {
        let p = d.path().join(format!("{i}.png"));
        image::RgbImage::from_pixel(900, 450, image::Rgb([i * 60, 10, 20]))
            .save(&p)
            .unwrap();
        let result = cache.get(&p, &manager, &cancel).unwrap();
        let thumb = result.thumbnail.unwrap();
        let im = image::open(&thumb).unwrap();
        assert_eq!((im.width(), im.height()), (640, 320));
        assert_eq!(im.to_rgb8().get_pixel(0, 0).0, [i * 60, 10, 20]);
        outputs.push(thumb);
    }
    assert!(!outputs[0].exists());
    assert!(outputs[1].exists());
    assert!(outputs[2].exists());
    let stats = cache.usage().unwrap();
    assert!(stats.0 <= 2 && stats.1 <= 1024 * 1024);
    let input = d.path().join("2.png");
    image::RgbImage::from_pixel(900, 450, image::Rgb([200, 5, 6]))
        .save(&input)
        .unwrap();
    let newer = cache
        .get(&input, &manager, &cancel)
        .unwrap()
        .thumbnail
        .unwrap();
    assert_ne!(newer, outputs[2]);
    assert_eq!(
        image::open(newer).unwrap().to_rgb8().get_pixel(0, 0).0,
        [200, 5, 6]
    );
    fs::write(d.path().join("no.txt"), "Türkçe").unwrap();
    let no = cache
        .get(&d.path().join("no.txt"), &manager, &cancel)
        .unwrap();
    assert!(no.thumbnail.is_none());
    assert!(no.reason.is_some());
}
