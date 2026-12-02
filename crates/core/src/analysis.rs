use crate::{Error, Format, JxlMode, Options, Result};
use serde::Serialize;
use std::{
    io::Cursor,
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
    time::Instant,
};
#[derive(Serialize)]
pub struct Candidate {
    pub format: Format,
    pub quality: u8,
    pub lossless: bool,
    pub bytes: usize,
    pub milliseconds: f64,
    pub global_ssim: f64,
}
#[derive(Serialize)]
pub struct Analysis {
    pub source_bytes: u64,
    pub width: u32,
    pub height: u32,
    pub sample_width: u32,
    pub sample_height: u32,
    pub baseline_png_bytes: usize,
    pub candidates: Vec<Candidate>,
}
fn check(c: &AtomicBool) -> Result<()> {
    if c.load(Ordering::Acquire) {
        Err(Error::Cancelled)
    } else {
        Ok(())
    }
}
/// Whole-sample SSIM on each RGBA channel; not local-window SSIM or a perceptual color metric.
fn ssim(a: &image::RgbaImage, b: &image::RgbaImage) -> Result<f64> {
    if a.dimensions() != b.dimensions() {
        return Err(Error::Verification("Analysis dimensions".into()));
    }
    let n = f64::from(a.width()) * f64::from(a.height());
    let mut total = 0.;
    let channels = if a.pixels().all(|p| p[3] == 255) && b.pixels().all(|p| p[3] == 255) {
        3
    } else {
        4
    };
    for channel in 0..channels {
        let (mut x, mut y, mut xx, mut yy, mut xy) = (0., 0., 0., 0., 0.);
        for (a, b) in a.pixels().zip(b.pixels()) {
            let av = f64::from(a[channel]);
            let bv = f64::from(b[channel]);
            x += av;
            y += bv;
            xx += av * av;
            yy += bv * bv;
            xy += av * bv;
        }
        let (mx, my) = (x / n, y / n);
        let (vx, vy, cov) = (
            (xx / n - mx * mx).max(0.),
            (yy / n - my * my).max(0.),
            xy / n - mx * my,
        );
        let (c1, c2) = (6.5025, 58.5225);
        total +=
            ((2. * mx * my + c1) * (2. * cov + c2)) / ((mx * mx + my * my + c1) * (vx + vy + c2));
    }
    Ok((total / channels as f64).clamp(0., 1.))
}
pub fn analyze(input: &Path, cancel: &AtomicBool) -> Result<Analysis> {
    check(cancel)?;
    let info = crate::inspect_cancellable(input, cancel)?;
    if !matches!(
        info.format,
        Format::Png | Format::Jpeg | Format::Webp | Format::Jxl | Format::Tiff
    ) {
        return Err(Error::Unsupported("Analysis needs a static image".into()));
    }
    // Interactive and single threaded on a 512 px sample: it must not queue
    // behind conversions that hold the shared CPU budget.
    let bytes = crate::detect::read_limited(input)?;
    let image = crate::detect::decode(&bytes)?;
    let sample = image.thumbnail(512, 512).to_rgba8();
    drop(image);
    let mut cursor = Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(sample.clone())
        .write_to(&mut cursor, image::ImageFormat::Png)
        .map_err(|e| Error::Input(e.to_string()))?;
    let png = cursor.into_inner();
    let mut candidates = vec![];
    for (format, lossless, quality) in [
        (Format::Png, true, 100),
        (Format::Webp, true, 85),
        (Format::Webp, false, 80),
        (Format::Webp, false, 60),
        (Format::Jpeg, false, 85),
        (Format::Jxl, true, 85),
        (Format::Jxl, false, 85),
    ] {
        check(cancel)?;
        let start = Instant::now();
        let (data, verified_lossless, cached) = crate::engines::run(
            "image",
            std::slice::from_ref(&png),
            format,
            &Options {
                lossless,
                quality,
                jxl_mode: if lossless {
                    JxlMode::PixelLossless
                } else {
                    JxlMode::Lossy
                },
                metadata: crate::metadata::MetadataMode::Strip,
                ..Default::default()
            },
        )?;
        let encode_ms = start.elapsed().as_secs_f64() * 1000.;
        let decoded = crate::detect::decode(&data)?;
        if verified_lossless
            && !crate::pixels_equal(&image::DynamicImage::ImageRgba8(sample.clone()), &decoded)
        {
            return Err(Error::Verification("Analysis lossless samples".into()));
        }
        drop(cached);
        let metric = ssim(&sample, &decoded.to_rgba8())?;
        candidates.push(Candidate {
            format,
            quality,
            lossless: verified_lossless,
            bytes: data.len(),
            milliseconds: encode_ms,
            global_ssim: metric,
        });
    }
    check(cancel)?;
    Ok(Analysis {
        source_bytes: info.bytes,
        width: info.width,
        height: info.height,
        sample_width: sample.width(),
        sample_height: sample.height(),
        baseline_png_bytes: png.len(),
        candidates,
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn opaque_alpha_does_not_inflate_ssim() {
        let a = image::RgbaImage::from_pixel(2, 2, image::Rgba([0, 0, 0, 255]));
        let b = image::RgbaImage::from_pixel(2, 2, image::Rgba([255, 255, 255, 255]));
        assert!(super::ssim(&a, &b).unwrap() < 0.001);
    }
}
