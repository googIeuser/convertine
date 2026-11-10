use image::DynamicImage;
/// Exact sample comparison. Fast path is a borrowed native buffer comparison;
/// mixed layouts normalize one pixel on the stack, never full RGBA16 images.
pub fn pixels_equal(left: &DynamicImage, right: &DynamicImage) -> bool {
    if left.width() != right.width() || left.height() != right.height() {
        return false;
    }
    if left.color() == right.color() {
        return left.as_bytes() == right.as_bytes();
    }
    let lc = left.color();
    let rc = right.color();
    let lb = lc.bits_per_pixel() / u16::from(lc.channel_count());
    let rb = rc.bits_per_pixel() / u16::from(rc.channel_count());
    if !matches!(lb, 8 | 16) || !matches!(rb, 8 | 16) {
        return false;
    }
    let ls = usize::from(lc.bytes_per_pixel());
    let rs = usize::from(rc.bytes_per_pixel());
    left.as_bytes()
        .chunks_exact(ls)
        .zip(right.as_bytes().chunks_exact(rs))
        .all(|(a, b)| pixel(a, lc.channel_count(), lb) == pixel(b, rc.channel_count(), rb))
}
fn pixel(bytes: &[u8], channels: u8, bits: u16) -> [u16; 4] {
    let sample = |i: usize| {
        if bits == 8 {
            u16::from(bytes[i]) * 257
        } else {
            u16::from_ne_bytes([bytes[i * 2], bytes[i * 2 + 1]])
        }
    };
    match channels {
        1 => {
            let l = sample(0);
            [l, l, l, u16::MAX]
        }
        2 => {
            let l = sample(0);
            [l, l, l, sample(1)]
        }
        3 => [sample(0), sample(1), sample(2), u16::MAX],
        _ => [sample(0), sample(1), sample(2), sample(3)],
    }
}
