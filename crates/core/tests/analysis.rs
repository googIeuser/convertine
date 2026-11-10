mod support;
use convertine_core::*;
#[test]
fn compression_results_are_measured_decoded_and_lossless_equal() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("test.png");
    image::RgbaImage::from_fn(32, 24, |x, y| image::Rgba([x as u8, y as u8, 128, 255]))
        .save(&p)
        .unwrap();
    let result = analysis::analyze(&p, &std::sync::atomic::AtomicBool::new(false)).unwrap();
    assert_eq!((result.width, result.height), (32, 24));
    assert!(!result.candidates.is_empty());
    for c in result.candidates {
        assert!(c.bytes > 0);
        assert!((0.0..=1.0).contains(&c.global_ssim));
        if c.lossless {
            assert!((c.global_ssim - 1.).abs() < 1e-9);
        }
    }
    assert!(matches!(
        analysis::analyze(&p, &std::sync::atomic::AtomicBool::new(true)),
        Err(Error::Cancelled)
    ));
}
