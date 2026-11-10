use crate::{Error, Options, Result};
use libwebp_sys::*;
struct Picture(WebPPicture);
impl Drop for Picture {
    fn drop(&mut self) {
        unsafe { WebPPictureFree(&mut self.0) }
    }
}
struct Writer(WebPMemoryWriter);
impl Drop for Writer {
    fn drop(&mut self) {
        unsafe { WebPMemoryWriterClear(&mut self.0) }
    }
}
pub(crate) fn encode(rgba: &image::RgbaImage, o: &Options) -> Result<Vec<u8>> {
    if rgba.width() == 0 || rgba.height() == 0 || rgba.width() > 16383 || rgba.height() > 16383 {
        return Err(Error::Unsupported(
            "WebP dimensions must be 1–16383 pixels".into(),
        ));
    }
    let mut config =
        WebPConfig::new().map_err(|_| Error::Input("WebP ABI configuration".into()))?;
    config.lossless = i32::from(o.lossless);
    config.quality = f32::from(o.quality);
    config.exact = 1;
    config.thread_level = 0;
    let mut picture =
        Picture(WebPPicture::new().map_err(|_| Error::Input("WebP ABI picture".into()))?);
    picture.0.use_argb = 1;
    picture.0.width = rgba.width() as i32;
    picture.0.height = rgba.height() as i32;
    // SAFETY: ImageBuffer guarantees width*height*4 initialized bytes. Dimensions
    // fit libwebp's i32 stride. All C allocations are owned by the two RAII guards.
    unsafe {
        if WebPValidateConfig(&config) == 0
            || WebPPictureImportRGBA(&mut picture.0, rgba.as_raw().as_ptr(), picture.0.width * 4)
                == 0
        {
            return Err(Error::Input("WebP pixel import".into()));
        }
        let mut raw = std::mem::MaybeUninit::uninit();
        WebPMemoryWriterInit(raw.as_mut_ptr());
        let mut writer = Writer(raw.assume_init());
        picture.0.writer = Some(WebPMemoryWrite);
        picture.0.custom_ptr = std::ptr::from_mut(&mut writer.0).cast();
        if WebPEncode(&config, &mut picture.0) == 0 {
            return Err(Error::Input(format!("WebP: {:?}", picture.0.error_code)));
        }
        if writer.0.mem.is_null() || writer.0.size > crate::MAX_BYTES as usize {
            return Err(Error::Limit("WebP output".into()));
        }
        Ok(std::slice::from_raw_parts(writer.0.mem, writer.0.size).to_vec())
    }
}
