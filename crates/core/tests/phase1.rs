mod support;
use convertine_core::*;
use image::{DynamicImage, RgbaImage};
use std::{fs, sync::atomic::AtomicBool};

fn fixture(dir: &std::path::Path, name: &str) -> std::path::PathBuf {
    let p = dir.join(name);
    DynamicImage::ImageRgba8(RgbaImage::from_fn(19, 13, |x, y| {
        image::Rgba([
            x as u8 * 9,
            y as u8 * 17,
            83,
            if x % 2 == 0 { 255 } else { 71 },
        ])
    }))
    .save_with_format(&p, image::ImageFormat::Png)
    .unwrap();
    p
}
#[test]
fn magic_and_registry() {
    let d = tempfile::tempdir().unwrap();
    let p = fixture(d.path(), "wrong.jpg");
    let i = inspect(&p).unwrap();
    assert_eq!(i.format, Format::Png);
    assert!(i.extension_mismatch);
    assert!(
        Registry::default()
            .targets(Format::Png)
            .contains(&Format::Jxl)
    );
    assert!(Registry::default().path(Format::Png, Format::Pdf).is_ok());
    assert!(Registry::default().path(Format::Pdf, Format::Png).is_err());
}
#[test]
fn real_conversions() {
    let d = tempfile::tempdir().unwrap();
    let p = fixture(d.path(), "çalışma ğüş 文件.png");
    for to in [Format::Pdf, Format::Webp, Format::Jpeg, Format::Jxl] {
        let req = Request {
            inputs: vec![p.clone()],
            to,
            output_dir: d.path().join(to.extension()),
            options: Options {
                lossless: to != Format::Jpeg,
                ..Options::default()
            },
            conflict: Conflict::Rename,
        };
        let r = convert(&req, &AtomicBool::new(false)).unwrap();
        assert!(r.output.exists());
        assert!(r.output_bytes > 0);
        if to == Format::Pdf {
            assert_eq!(
                lopdf::Document::load(&r.output).unwrap().get_pages().len(),
                1
            );
        }
        if to == Format::Webp {
            assert_eq!(
                image::open(&r.output).unwrap().to_rgba8(),
                image::open(&p).unwrap().to_rgba8()
            );
        }
        if to == Format::Jxl {
            let back = convert(
                &Request {
                    inputs: vec![r.output],
                    to: Format::Png,
                    output_dir: d.path().join("back"),
                    options: Options::default(),
                    conflict: Conflict::Rename,
                },
                &AtomicBool::new(false),
            )
            .unwrap();
            assert_eq!(
                image::open(back.output).unwrap().to_rgba8(),
                image::open(&p).unwrap().to_rgba8()
            );
        }
    }
}
#[test]
fn jpeg_reconstruction() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("photo.jpg");
    DynamicImage::new_rgb8(31, 27).save(&p).unwrap();
    let r = verify_jxl(&p).unwrap();
    assert!(r.sha256_match);
}
#[test]
fn cancelled_corrupt_and_conflicts() {
    let d = tempfile::tempdir().unwrap();
    let p = fixture(d.path(), "a.png");
    let req = Request {
        inputs: vec![p],
        to: Format::Webp,
        output_dir: d.path().join("out"),
        options: Options::default(),
        conflict: Conflict::Rename,
    };
    assert!(matches!(
        convert(&req, &AtomicBool::new(true)),
        Err(Error::Cancelled)
    ));
    let a = convert(&req, &AtomicBool::new(false)).unwrap();
    let b = convert(&req, &AtomicBool::new(false)).unwrap();
    assert_ne!(a.output, b.output);
    fs::write(d.path().join("bad.png"), b"\x89PNG\r\n\x1a\ncorrupt").unwrap();
    assert!(inspect(&d.path().join("bad.png")).is_err());
}
