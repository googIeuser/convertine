mod support;
use convertine_core::*;
use std::{
    fs,
    io::{Cursor, Read, Seek, SeekFrom},
    sync::atomic::AtomicBool,
};
struct Counted {
    data: Cursor<Vec<u8>>,
    read: usize,
}
impl Read for Counted {
    fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
        let n = self.data.read(b)?;
        self.read += n;
        Ok(n)
    }
}
impl Seek for Counted {
    fn seek(&mut self, p: SeekFrom) -> std::io::Result<u64> {
        self.data.seek(p)
    }
}
#[test]
fn probe_does_not_read_jpeg_payload() {
    let mut v = Vec::new();
    image::codecs::jpeg::JpegEncoder::new(&mut v)
        .encode_image(&image::DynamicImage::new_rgb8(24, 12))
        .unwrap();
    v.resize(20 * 1024 * 1024, 0);
    let mut reader = Counted {
        data: Cursor::new(v),
        read: 0,
    };
    let info = probe(&mut reader, &ResourceLimits::default()).unwrap();
    assert_eq!((info.width, info.height), (24, 12));
    assert!(reader.read < 8192, "read {} bytes", reader.read);
}
fn check_large_metadata(bytes: Vec<u8>, format: Format) {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join(format!("photo.{}", format.extension()));
    assert!(bytes.len() > 1024 * 1024);
    fs::write(&path, &bytes).unwrap();
    let mut reader = Counted {
        data: Cursor::new(bytes),
        read: 0,
    };
    probe(&mut reader, &ResourceLimits::default()).unwrap();
    assert!(reader.read < 8192, "read {} bytes", reader.read);
    let info = inspect(&path).unwrap();
    assert_eq!((info.format, info.width, info.height), (format, 24, 12));
    let original = image::open(&path).unwrap().to_rgb8();
    let request = Request {
        inputs: vec![path],
        to: Format::Webp,
        output_dir: d.path().into(),
        options: Options {
            lossless: true,
            ..Default::default()
        },
        conflict: Conflict::Rename,
    };
    let output = convert(&request, &AtomicBool::new(false)).unwrap();
    assert_eq!(image::open(output.output).unwrap().to_rgb8(), original);
}
#[test]
fn png_with_large_itxt_before_image_data() {
    let mut bytes = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut bytes, 24, 12);
        encoder.set_color(png::ColorType::Rgb);
        encoder
            .add_itxt_chunk("Description".into(), "x".repeat(2 * 1024 * 1024))
            .unwrap();
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&[180; 24 * 12 * 3]).unwrap();
        writer.finish().unwrap();
    }
    check_large_metadata(bytes, Format::Png);
}
#[test]
fn jpeg_with_many_app_segments_before_scan() {
    let mut jpeg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new(&mut jpeg)
        .encode_image(&image::DynamicImage::new_rgb8(24, 12))
        .unwrap();
    let mut bytes = jpeg[..2].to_vec();
    // Include non-EXIF APP1 segments, which share a marker with EXIF.
    for marker in [0xe1, 0xee].into_iter().cycle().take(36) {
        bytes.extend_from_slice(&[0xff, marker, 0xff, 0xff]);
        bytes.resize(bytes.len() + usize::from(u16::MAX) - 2, b' ');
    }
    bytes.extend_from_slice(&jpeg[2..]);
    check_large_metadata(bytes, Format::Jpeg);
}
#[test]
fn decoded_budget_handles_268mp_and_rejects_bombs() {
    let l = ResourceLimits::default();
    assert!(l.estimate(16384, 16384, 4, 8).is_ok());
    assert!(l.estimate(16384, 16384, 4, 16).is_err());
    assert!(l.estimate(u32::MAX, u32::MAX, 4, 16).is_err());
    let small = ResourceLimits {
        decoded_bytes: 1024,
        ..l
    };
    assert!(small.estimate(100, 100, 4, 8).is_err());
}
