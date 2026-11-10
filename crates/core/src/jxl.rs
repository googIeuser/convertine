use crate::{Error, JxlMode, Options, Result};
use image::{DynamicImage, ImageBuffer};
use std::ffi::c_void;
unsafe extern "C" {
    fn convertine_jxl_free(p: *mut c_void);
    fn convertine_jxl_icc(p: *const u8, n: usize, out: *mut *mut u8, size: *mut usize) -> i32;
    fn convertine_jxl_encode(
        p: *const u8,
        n: usize,
        w: u32,
        h: u32,
        bits: u32,
        mode: i32,
        distance: f32,
        effort: i32,
        out: *mut *mut u8,
        size: *mut usize,
        threads: usize,
        channels: u32,
        icc: *const u8,
        icc_size: usize,
        exif: *const u8,
        exif_size: usize,
    ) -> i32;
    fn convertine_jxl_decode(
        p: *const u8,
        n: usize,
        reconstruct: i32,
        probe: i32,
        w: *mut u32,
        h: *mut u32,
        bits: *mut u32,
        out: *mut *mut u8,
        size: *mut usize,
        budget: u64,
        threads: usize,
        channels: *mut u32,
    ) -> i32;
}
// The bridge owns C allocations; every successful allocation is copied and freed here.
fn take(p: *mut u8, n: usize) -> Result<Vec<u8>> {
    if p.is_null() {
        return Err(Error::Input("libjxl output limit".into()));
    }
    // SAFETY: bridge returns an initialized allocation of exactly n bytes.
    let v = unsafe { std::slice::from_raw_parts(p, n).to_vec() };
    unsafe { convertine_jxl_free(p.cast()) };
    Ok(v)
}
pub fn encode_reconstruction(data: &[u8], o: &Options) -> Result<Vec<u8>> {
    let (mut p, mut n) = (std::ptr::null_mut(), 0);
    let status = crate::profile::timed("encode.jxl", || unsafe {
        convertine_jxl_encode(
            data.as_ptr(),
            data.len(),
            0,
            0,
            8,
            0,
            0.0,
            i32::from(o.effort),
            &mut p,
            &mut n,
            crate::current_codec_threads(),
            3,
            std::ptr::null(),
            0,
            std::ptr::null(),
            0,
        )
    });
    if status == 3 {
        return Err(Error::Unsupported(
            "JPEG reconstruction is unsupported for this JPEG; choose pixel_lossless or lossy mode"
                .into(),
        ));
    }
    if status != 0 {
        return Err(Error::Input("libjxl encoding failed".into()));
    }
    take(p, n)
}
pub fn encode(data: &[u8], image: &DynamicImage, jpeg: bool, o: &Options) -> Result<Vec<u8>> {
    if jpeg && o.jxl_mode == JxlMode::Reconstruction {
        return encode_reconstruction(data, o);
    }
    let mode = if o.lossless || o.jxl_mode == JxlMode::PixelLossless {
        1
    } else {
        2
    };
    let channels = u32::from(image.color().channel_count());
    let bits = u32::from(image.color().bits_per_pixel()) / channels;
    if !matches!(bits, 8 | 16) {
        return Err(Error::Unsupported(
            "JXL requires integer 8/16-bit samples".into(),
        ));
    }
    let m = crate::metadata::normalized(data, o.metadata)?;
    let icc = m.icc.as_deref().unwrap_or(&[]);
    let exif = m.exif.as_deref().unwrap_or(&[]);
    let input = crate::profile::timed("encode.prepare", || image.as_bytes());
    let (mut p, mut n) = (std::ptr::null_mut(), 0);
    let status = crate::profile::timed("encode.jxl", || unsafe {
        convertine_jxl_encode(
            input.as_ptr(),
            input.len(),
            image.width(),
            image.height(),
            bits,
            mode,
            ((100 - o.quality) as f32 / 10.0).max(0.1),
            i32::from(o.effort),
            &mut p,
            &mut n,
            crate::current_codec_threads(),
            channels,
            icc.as_ptr(),
            icc.len(),
            exif.as_ptr(),
            exif.len(),
        )
    });
    if status != 0 {
        return Err(Error::Input("libjxl pixel encoding failed".into()));
    }
    take(p, n)
}
fn raw(data: &[u8], reconstruct: bool, probe: bool) -> Result<(Vec<u8>, u32, u32, u32, u32)> {
    let (mut w, mut h, mut bits, mut n) = (0, 0, 0, 0);
    let mut p = std::ptr::null_mut();
    let mut channels = 0;
    // SAFETY: input slice and out parameters are valid for the duration of the call.
    let status = unsafe {
        convertine_jxl_decode(
            data.as_ptr(),
            data.len(),
            i32::from(reconstruct),
            i32::from(probe),
            &mut w,
            &mut h,
            &mut bits,
            &mut p,
            &mut n,
            crate::ResourceLimits::current()?.decoded_bytes,
            crate::current_codec_threads(),
            &mut channels,
        )
    };
    if status == 2 {
        return Err(Error::Unsupported(
            "JPEG reconstruction data missing".into(),
        ));
    }
    if status != 0 {
        return Err(Error::Input(
            "libjxl: corrupt, animated, HDR or oversized image".into(),
        ));
    }
    Ok((
        if probe { Vec::new() } else { take(p, n)? },
        w,
        h,
        bits,
        channels,
    ))
}
pub fn header(data: &[u8], limits: &crate::ResourceLimits) -> Result<(u32, u32, u8)> {
    let (mut w, mut h, mut bits, mut n) = (0, 0, 0, 0);
    let mut p = std::ptr::null_mut();
    let mut channels = 0;
    let status = unsafe {
        convertine_jxl_decode(
            data.as_ptr(),
            data.len(),
            0,
            1,
            &mut w,
            &mut h,
            &mut bits,
            &mut p,
            &mut n,
            limits.decoded_bytes,
            1,
            &mut channels,
        )
    };
    if status != 0 {
        return Err(Error::Input("Could not read the JXL header".into()));
    }
    Ok((w, h, bits as u8))
}
pub fn reconstruct(data: &[u8]) -> Result<Vec<u8>> {
    crate::profile::timed("reconstruct.jxl", || Ok(raw(data, true, false)?.0))
}
pub fn decode(data: &[u8]) -> Result<DynamicImage> {
    let (v, w, h, bits, channels) = raw(data, false, false)?;
    macro_rules! build {
        ($variant:ident,$data:expr) => {
            Ok(DynamicImage::$variant(
                ImageBuffer::from_raw(w, h, $data)
                    .ok_or_else(|| Error::Input("JXL sample dimensions".into()))?,
            ))
        };
    }
    if bits == 16 {
        let words: Vec<u16> = v
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_ne_bytes(*c))
            .collect();
        match channels {
            1 => build!(ImageLuma16, words),
            2 => build!(ImageLumaA16, words),
            3 => build!(ImageRgb16, words),
            4 => build!(ImageRgba16, words),
            _ => Err(Error::Input("JXL channels".into())),
        }
    } else {
        match channels {
            1 => build!(ImageLuma8, v),
            2 => build!(ImageLumaA8, v),
            3 => build!(ImageRgb8, v),
            4 => build!(ImageRgba8, v),
            _ => Err(Error::Input("JXL channels".into())),
        }
    }
}

pub fn icc(data: &[u8]) -> Result<Vec<u8>> {
    let (mut p, mut n) = (std::ptr::null_mut(), 0);
    let status = unsafe { convertine_jxl_icc(data.as_ptr(), data.len(), &mut p, &mut n) };
    if status != 0 {
        return Err(Error::Input("JXL ICC profile".into()));
    }
    take(p, n)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejected_reconstruction_suggests_pixel_modes() {
        let error =
            encode_reconstruction(b"not a supported JPEG", &Options::default()).unwrap_err();
        assert!(matches!(error, Error::Unsupported(_)));
        let message = error.to_string();
        assert!(message.contains("pixel_lossless"));
        assert!(message.contains("lossy"));
    }
}
