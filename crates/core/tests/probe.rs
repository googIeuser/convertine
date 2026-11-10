mod support;
use convertine_core::*;
use std::io::{Cursor, Read, Seek, SeekFrom};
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
