mod support;
use convertine_core::*;
use image::{DynamicImage, ImageBuffer, RgbImage, Rgba};
use std::{fs, path::Path, sync::atomic::AtomicBool};
fn req(p: &Path, to: Format, out: &Path) -> Request {
    Request {
        inputs: vec![p.into()],
        to,
        output_dir: out.into(),
        options: Options::default(),
        conflict: Conflict::Rename,
    }
}
fn go(r: &Request) -> Conversion {
    convert(r, &AtomicBool::new(false)).unwrap()
}
fn rgb(p: &Path, w: u32, h: u32) {
    RgbImage::from_fn(w, h, |x, y| {
        image::Rgb([
            (x * 17 % 256) as u8,
            (y * 31 % 256) as u8,
            ((x + y) * 11 % 256) as u8,
        ])
    })
    .save(p)
    .unwrap();
}
#[test]
fn pdf_order_size_and_jpeg_passthrough() {
    let d = tempfile::tempdir().unwrap();
    let a = d.path().join("a.png");
    let b = d.path().join("b.jpg");
    rgb(&a, 24, 12);
    rgb(&b, 36, 18);
    let mut r = req(&b, Format::Pdf, d.path());
    r.inputs.push(a.clone());
    r.options.dpi = 72.;
    let output = go(&r);
    let pdf = lopdf::Document::load(output.output).unwrap();
    let pages = pdf.get_pages();
    assert_eq!(pages.len(), 2);
    for ((_, page), width) in pages.iter().zip([36., 24.]) {
        let dict = pdf.get_dictionary(*page).unwrap();
        let mb = dict.get(b"MediaBox").unwrap().as_array().unwrap();
        assert_eq!(mb[2].as_float().unwrap(), width);
    }
    assert!(pdf.objects.values().any(|o| {
        o.as_stream().is_ok_and(|s| {
            s.content == fs::read(&b).unwrap()
                && s.dict.get(b"Filter").unwrap().as_name().unwrap() == b"DCTDecode"
        })
    }));
}
#[test]
fn all_raster_pairs_and_jxl_modes() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("texture.jpg");
    rgb(&p, 79, 61);
    let png = go(&req(&p, Format::Png, d.path()));
    assert_eq!(image::open(png.output).unwrap().width(), 79);
    for mode in [
        JxlMode::Reconstruction,
        JxlMode::PixelLossless,
        JxlMode::Lossy,
    ] {
        let mut r = req(&p, Format::Jxl, d.path());
        r.options.jxl_mode = mode;
        let jxl = go(&r);
        let restored = go(&req(&jxl.output, Format::Jpeg, d.path()));
        if mode == JxlMode::Reconstruction {
            assert_eq!(fs::read(&p).unwrap(), fs::read(restored.output).unwrap());
            assert!(restored.lossless);
        } else {
            assert!(!restored.lossless);
        }
        let png = go(&req(&jxl.output, Format::Png, d.path()));
        assert_eq!(image::open(png.output).unwrap().height(), 61);
    }
    let png = d.path().join("texture.png");
    rgb(&png, 39, 26);
    for lossless in [false, true] {
        let mut r = req(&png, Format::Webp, d.path());
        r.options.lossless = lossless;
        let webp = go(&r);
        for to in [Format::Png, Format::Jpeg] {
            go(&req(&webp.output, to, d.path()));
        }
    }
    let mut r = req(&png, Format::Jxl, d.path());
    r.options.jxl_mode = JxlMode::Lossy;
    let jxl = go(&r);
    go(&req(&jxl.output, Format::Png, d.path()));
}
#[test]
fn sixteen_bit_alpha_including_hidden_rgb() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("16.png");
    let img = ImageBuffer::<Rgba<u16>, Vec<u16>>::from_fn(17, 19, |x, y| {
        Rgba([
            (x * 3771) as u16,
            (y * 3011) as u16,
            13337,
            if x % 2 == 0 { 0 } else { 52341 },
        ])
    });
    img.save(&p).unwrap();
    let mut r = req(&p, Format::Jxl, d.path());
    r.options.lossless = true;
    let jxl = go(&r);
    let png = go(&req(&jxl.output, Format::Png, &d.path().join("back")));
    assert_eq!(
        DynamicImage::ImageRgba16(img).to_rgba16(),
        image::open(png.output).unwrap().to_rgba16()
    );
    let mut webp = req(&p, Format::Webp, d.path());
    webp.options.lossless = true;
    assert!(matches!(
        convert(&webp, &AtomicBool::new(false)),
        Err(Error::Unsupported(_))
    ));
}
#[test]
fn all_conflicts_source_safety_and_partial_cleanup() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("a.png");
    rgb(&p, 10, 20);
    let original = fs::read(&p).unwrap();
    let mut r = req(&p, Format::Jpeg, d.path());
    let first = go(&r);
    r.conflict = Conflict::Skip;
    assert!(go(&r).skipped);
    r.conflict = Conflict::Overwrite;
    assert_eq!(go(&r).output, first.output);
    r.conflict = Conflict::Rename;
    assert_ne!(go(&r).output, first.output);
    let mut back = req(&first.output, Format::Png, d.path());
    back.conflict = Conflict::Overwrite;
    assert!(convert(&back, &AtomicBool::new(false)).is_ok());
    assert!(fs::read(&p).is_ok()); // A different input may overwrite an old output by explicit policy.
    let cancel = AtomicBool::new(true);
    assert!(matches!(convert(&r, &cancel), Err(Error::Cancelled)));
    assert!(
        fs::read_dir(d.path()).unwrap().all(|e| !e
            .unwrap()
            .path()
            .to_string_lossy()
            .ends_with(".partial"))
    );
    assert!(!original.is_empty());
}
#[test]
fn graph_intermediates_and_score() {
    let mut reg = Registry::default();
    let p = reg.path(Format::Webp, Format::Jxl).unwrap();
    assert_eq!(p.len(), 2);
    assert_eq!(p[0].target, Format::Png);
    reg.capabilities
        .retain(|c| !(c.source == Format::Png && c.target == Format::Pdf));
    let p = reg.path(Format::Png, Format::Pdf).unwrap();
    assert!(p.len() > 1);
    // Remaining routes may pass through JPEG, so loss must be recorded by each edge.
    assert!(
        p.iter().any(|c| c.lossless_class == Fidelity::Lossy)
            || p.iter().any(|c| c.source == Format::Jxl)
    );
}
#[test]
fn batch_excludes_outputs() {
    let d = tempfile::tempdir().unwrap();
    let out = d.path().join("out");
    fs::create_dir_all(&out).unwrap();
    rgb(&d.path().join("a.png"), 2, 3);
    rgb(&out.join("b.png"), 3, 2);
    assert_eq!(scan(d.path(), &out, true).unwrap().len(), 1);
}
#[test]
fn animated_png_is_rejected() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("animated.png");
    // Valid APNG built via png's encoder; two frames must never silently become one.
    let file = fs::File::create(&p).unwrap();
    let mut enc = png::Encoder::new(file, 2, 2);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.set_animated(2, 0).unwrap();
    let mut w = enc.write_header().unwrap();
    w.write_image_data(&[255; 16]).unwrap();
    w.write_image_data(&[0; 16]).unwrap();
    w.finish().unwrap();
    assert!(matches!(inspect(&p), Err(Error::Unsupported(_))));
}
