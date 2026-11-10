mod support;
use convertine_core::*;
use image::{DynamicImage, RgbImage};
use std::{fs, path::Path, sync::atomic::AtomicBool};

fn oriented_jpeg(dir: &Path, orientation: u16) -> std::path::PathBuf {
    let image = RgbImage::from_fn(24, 12, |x, y| {
        image::Rgb([(x * 9) as u8, (y * 17) as u8, 37])
    });
    let mut jpeg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 95)
        .encode_image(&DynamicImage::ImageRgb8(image))
        .unwrap();
    let mut exif = b"Exif\0\0II\x2a\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0".to_vec();
    exif.extend_from_slice(&orientation.to_le_bytes());
    exif.extend_from_slice(&[0; 6]);
    let mut out = jpeg[..2].to_vec();
    out.extend_from_slice(&[0xff, 0xe1]);
    out.extend_from_slice(&((exif.len() + 2) as u16).to_be_bytes());
    out.extend(exif);
    out.extend_from_slice(&jpeg[2..]);
    let p = dir.join(format!("orientation-{orientation}.jpg"));
    fs::write(&p, out).unwrap();
    p
}
fn request(p: &Path, to: Format, out: &Path) -> Request {
    Request {
        inputs: vec![p.into()],
        to,
        output_dir: out.into(),
        options: Options::default(),
        conflict: Conflict::Rename,
    }
}
#[test]
fn phone_orientation_applies_to_pixel_paths() {
    let d = tempfile::tempdir().unwrap();
    for orientation in [6, 3] {
        let p = oriented_jpeg(d.path(), orientation);
        let raw = image::open(&p).unwrap();
        let expected = if orientation == 6 {
            raw.rotate90()
        } else {
            raw.rotate180()
        };
        for to in [Format::Png, Format::Webp, Format::Jxl] {
            let mut r = request(&p, to, d.path());
            r.options.lossless = true;
            r.options.jxl_mode = JxlMode::PixelLossless;
            let result = convert(&r, &AtomicBool::new(false)).unwrap();
            let output = if to == Format::Jxl {
                convert(
                    &request(&result.output, Format::Png, &d.path().join("back")),
                    &AtomicBool::new(false),
                )
                .unwrap()
                .output
            } else {
                result.output
            };
            assert_eq!(
                image::open(output).unwrap().to_rgba8(),
                expected.to_rgba8(),
                "orientation {orientation}, {to:?}"
            );
        }
    }
}
#[test]
fn orientation_applies_to_lossy_jpeg_and_jxl() {
    let d = tempfile::tempdir().unwrap();
    let p = oriented_jpeg(d.path(), 3);
    let expected = image::open(&p).unwrap().rotate180().to_rgb8();
    for to in [Format::Jpeg, Format::Jxl] {
        let mut r = request(&p, to, d.path());
        r.options.quality = 95;
        r.options.jxl_mode = JxlMode::Lossy;
        let result = convert(&r, &AtomicBool::new(false)).unwrap();
        let output = if to == Format::Jxl {
            convert(
                &request(&result.output, Format::Png, &d.path().join("lossy-back")),
                &AtomicBool::new(false),
            )
            .unwrap()
            .output
        } else {
            result.output
        };
        let actual = image::open(output).unwrap().to_rgb8();
        assert_eq!(actual.dimensions(), expected.dimensions());
        let error: u64 = actual
            .as_raw()
            .iter()
            .zip(expected.as_raw())
            .map(|(a, b)| u64::from(a.abs_diff(*b)))
            .sum();
        assert!(error < actual.as_raw().len() as u64 * 10);
    }
}
#[test]
fn pdf_passthrough_rotates_without_reencoding() {
    let d = tempfile::tempdir().unwrap();
    for orientation in [6, 3] {
        let p = oriented_jpeg(d.path(), orientation);
        let r = convert(&request(&p, Format::Pdf, d.path()), &AtomicBool::new(false)).unwrap();
        let pdf = lopdf::Document::load(r.output).unwrap();
        let id = *pdf.get_pages().get(&1).unwrap();
        let page = pdf.get_dictionary(id).unwrap();
        let mb = page.get(b"MediaBox").unwrap().as_array().unwrap();
        assert_eq!(
            mb[2].as_float().unwrap(),
            if orientation == 6 { 9. } else { 18. }
        );
        let content = lopdf::content::Content::decode(&pdf.get_page_content(id).unwrap()).unwrap();
        let cm = content
            .operations
            .iter()
            .find(|o| o.operator == "cm")
            .unwrap();
        assert_ne!(
            cm.operands,
            vec![
                18.0.into(),
                0.into(),
                0.into(),
                9.0.into(),
                0.into(),
                0.into()
            ]
        );
        assert!(pdf.objects.values().any(|o| {
            o.as_stream()
                .is_ok_and(|s| s.content == fs::read(&p).unwrap())
        }));
    }
}
#[test]
fn ordinary_48mp_photo_passes_probe_budget() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("48mp.png");
    let mut enc = png::Encoder::new(fs::File::create(&p).unwrap(), 8000, 6000);
    enc.set_color(png::ColorType::Grayscale);
    enc.set_depth(png::BitDepth::Eight);
    enc.set_compression(png::Compression::Fast);
    let mut w = enc.write_header().unwrap();
    {
        use std::io::Write;
        let mut stream = w.stream_writer().unwrap();
        let row = vec![127; 8000];
        for _ in 0..6000 {
            stream.write_all(&row).unwrap();
        }
        stream.finish().unwrap();
    }
    w.finish().unwrap();
    let info = inspect(&p).unwrap();
    assert_eq!((info.width, info.height), (8000, 6000));
}
#[test]
fn recovery_removes_only_owned_partials_in_known_output_dirs() {
    let d = tempfile::tempdir().unwrap();
    let out = d.path().join("out");
    fs::create_dir(&out).unwrap();
    let p = d.path().join("source.png");
    DynamicImage::new_rgb8(2, 2).save(&p).unwrap();
    let db = d.path().join("queue.sqlite");
    let q = Queue::open(&db).unwrap();
    q.enqueue(&request(&p, Format::Webp, &out)).unwrap();
    drop(q);
    let stale = out.join(format!("{TEMP_PREFIX}Ab123Z.partial"));
    fs::write(&stale, b"unfinished").unwrap();
    fs::File::options()
        .write(true)
        .open(&stale)
        .unwrap()
        .set_times(
            fs::FileTimes::new().set_modified(
                std::time::SystemTime::now() - std::time::Duration::from_secs(11 * 60),
            ),
        )
        .unwrap();
    let foreign = out.join("notes.partial");
    fs::write(&foreign, b"keep").unwrap();
    let unrelated = d.path().join(format!("{TEMP_PREFIX}Ab123Z.partial"));
    fs::write(&unrelated, b"keep").unwrap();
    let _q = Queue::open(&db).unwrap();
    assert!(!stale.exists());
    assert!(foreign.exists());
    assert!(unrelated.exists());
}
#[test]
fn recovery_never_removes_a_known_source_even_if_its_name_matches() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join(format!("{TEMP_PREFIX}Ab123Z.partial"));
    DynamicImage::new_rgb8(2, 2)
        .save_with_format(&p, image::ImageFormat::Png)
        .unwrap();
    let before = fs::read(&p).unwrap();
    let db = d.path().join("source-safe.sqlite");
    let q = Queue::open(&db).unwrap();
    q.enqueue(&request(&p, Format::Webp, d.path())).unwrap();
    drop(q);
    let _q = Queue::open(&db).unwrap();
    assert_eq!(fs::read(p).unwrap(), before);
}
#[test]
fn five_thousand_jobs_are_returned_in_bounded_summary_pages() {
    let d = tempfile::tempdir().unwrap();
    let q = Queue::open(&d.path().join("paging.sqlite")).unwrap();
    let req = request(
        &d.path().join("photo.png"),
        Format::Webp,
        &d.path().join("out"),
    );
    q.enqueue_many(&vec![req; 5000]).unwrap();
    let start = std::time::Instant::now();
    let a = q.page(QueueView::Active, 0, 50).unwrap();
    let b = q.page(QueueView::Active, 50, 50).unwrap();
    assert_eq!(a.total, 5000);
    assert_eq!(a.counts["queued"], 5000);
    assert_eq!(a.rows.len(), 50);
    assert_eq!(b.rows.len(), 50);
    assert!(a.rows[49].id > b.rows[0].id);
    assert!(serde_json::to_vec(&a).unwrap().len() < 50_000);
    assert!(start.elapsed() < std::time::Duration::from_secs(2));
    assert!(q.page(QueueView::All, 0, 501).is_err());
    assert!(q.page(QueueView::History, 0, 50).unwrap().rows.is_empty());
}
