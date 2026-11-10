mod support;
use convertine_core::*;
use image::ImageEncoder;
use std::{fs, sync::atomic::AtomicBool};
#[test]
fn image_metadata_keep_strip_icc_and_normalized_orientation() {
    let d = tempfile::tempdir().unwrap();
    let input = d.path().join("base.png");
    image::DynamicImage::new_rgb8(24, 12).save(&input).unwrap();
    let cancel = AtomicBool::new(false);
    let request = |p: std::path::PathBuf, to| Request {
        inputs: vec![p],
        to,
        output_dir: d.path().join("out"),
        options: Options {
            lossless: true,
            ..Default::default()
        },
        conflict: Conflict::Rename,
    };
    let base = convert(&request(input.clone(), Format::Jxl), &cancel).unwrap();
    let icc = metadata::read(&fs::read(base.output).unwrap())
        .unwrap()
        .icc
        .unwrap();
    let exif = b"II\x2a\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x06\0\0\0\0\0\0\0".to_vec();
    let mut bytes = Vec::new();
    let mut encoder = image::codecs::png::PngEncoder::new(&mut bytes);
    encoder.set_icc_profile(icc.clone()).unwrap();
    encoder.set_exif_metadata(exif).unwrap();
    encoder
        .write_image(
            &vec![123; 24 * 12 * 3],
            24,
            12,
            image::ExtendedColorType::Rgb8,
        )
        .unwrap();
    fs::write(&input, bytes).unwrap();
    for to in [Format::Jpeg, Format::Webp, Format::Jxl, Format::Tiff] {
        let mut req = request(input.clone(), to);
        req.options.lossless = to != Format::Jpeg;
        let out = convert(&req, &cancel).unwrap();
        let md = metadata::read(&fs::read(&out.output).unwrap()).unwrap();
        assert_eq!(md.icc.as_ref(), Some(&icc), "{to:?}");
        if to != Format::Tiff {
            assert_eq!(
                image::metadata::Orientation::from_exif_chunk(md.exif.as_ref().unwrap())
                    .unwrap()
                    .to_exif(),
                1
            );
        }
        req.options.metadata = metadata::MetadataMode::Strip;
        let stripped = convert(&req, &cancel).unwrap();
        let md = metadata::read(&fs::read(stripped.output).unwrap()).unwrap();
        if to != Format::Jxl {
            assert!(md.icc.is_none());
        }
        assert!(md.exif.is_none());
    }
}
