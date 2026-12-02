use crate::{Error, Format, ResourceLimits, Result, jxl};
use image::{ImageDecoder, ImageReader, metadata::Orientation};
use serde::Serialize;
use std::{
    io::{Cursor, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
};
pub const MAX_BYTES: u64 = 512 * 1024 * 1024;
#[derive(Debug, Clone, Serialize)]
pub struct FileInfo {
    pub path: PathBuf,
    pub format: Format,
    pub extension_mismatch: bool,
    pub bytes: u64,
    pub width: u32,
    pub height: u32,
    pub orientation: u8,
    pub bits: u8,
    pub channels: u8,
    pub media: Option<crate::media::MediaInfo>,
}
#[derive(Debug, Clone, Copy)]
pub struct Probe {
    pub format: Format,
    pub width: u32,
    pub height: u32,
    pub orientation: u8,
    pub bits: u8,
    pub channels: u8,
}
impl Probe {
    pub fn display_dimensions(&self) -> (u32, u32) {
        if matches!(self.orientation, 5..=8) {
            (self.height, self.width)
        } else {
            (self.width, self.height)
        }
    }
    pub fn decoded_bytes(&self, limits: &ResourceLimits) -> Result<u64> {
        limits.estimate(self.width, self.height, 4, self.bits)
    }
}
pub fn magic(b: &[u8]) -> Result<Format> {
    if b.starts_with(b"\x89PNG\r\n\x1a\n") {
        Ok(Format::Png)
    } else if b.starts_with(&[0xff, 0xd8, 0xff]) {
        Ok(Format::Jpeg)
    } else if b.len() >= 12 && &b[..4] == b"RIFF" && &b[8..12] == b"WEBP" {
        Ok(Format::Webp)
    } else if b.starts_with(&[0xff, 0x0a]) || b.starts_with(b"\0\0\0\x0cJXL \r\n\x87\n") {
        Ok(Format::Jxl)
    } else if b.starts_with(b"II*\0") || b.starts_with(b"MM\0*") {
        Ok(Format::Tiff)
    } else if b.starts_with(b"%PDF-") {
        Ok(Format::Pdf)
    } else {
        Err(Error::Unsupported("Unrecognized file contents".into()))
    }
}
struct Header<'a, R> {
    r: &'a mut R,
    remaining: u64,
    skip_remaining: u64,
}
impl<R: Read + Seek> Header<'_, R> {
    fn bytes(&mut self, n: usize) -> Result<Vec<u8>> {
        self.charge(n as u64)?;
        let mut v = vec![0; n];
        self.r.read_exact(&mut v).map_err(|e| {
            if e.kind() == std::io::ErrorKind::UnexpectedEof {
                Error::Input("Incomplete file header".into())
            } else {
                e.into()
            }
        })?;
        Ok(v)
    }
    fn charge(&mut self, n: u64) -> Result<()> {
        self.remaining = self
            .remaining
            .checked_sub(n)
            .ok_or_else(|| Error::Limit("Header inspection budget exceeded (1 MiB)".into()))?;
        Ok(())
    }
    fn skip(&mut self, n: u64) -> Result<()> {
        // Seeking past uninterpreted metadata costs no buffer space. Each
        // chunk/marker still consumes read budget, and seeks are forward-only.
        self.skip_remaining = self
            .skip_remaining
            .checked_sub(n)
            .ok_or_else(|| Error::Limit("Input limit is 512 MiB".into()))?;
        self.r.seek(SeekFrom::Current(n as i64))?;
        Ok(())
    }
}
fn be32(v: &[u8]) -> u32 {
    u32::from_be_bytes([v[0], v[1], v[2], v[3]])
}
pub fn probe<R: Read + Seek>(r: &mut R, limits: &ResourceLimits) -> Result<Probe> {
    let mut signature = Vec::new();
    r.by_ref().take(12).read_to_end(&mut signature)?;
    let format = magic(&signature)?;
    r.seek(SeekFrom::Start(0))?;
    let mut h = Header {
        r,
        remaining: limits.header_bytes,
        skip_remaining: MAX_BYTES,
    };
    let mut p = Probe {
        format,
        width: 0,
        height: 0,
        orientation: 1,
        bits: 8,
        channels: 4,
    };
    match format {
        Format::Jpeg => {
            h.bytes(2)?;
            let mut found = false;
            loop {
                if h.bytes(1)?[0] != 0xff {
                    return Err(Error::Input("JPEG marker".into()));
                }
                let mut marker = h.bytes(1)?[0];
                while marker == 0xff {
                    marker = h.bytes(1)?[0];
                }
                if marker == 0xda || marker == 0xd9 {
                    break;
                }
                if marker == 1 || (0xd0..=0xd7).contains(&marker) {
                    continue;
                }
                let l = h.bytes(2)?;
                let len = u16::from_be_bytes([l[0], l[1]]) as usize;
                if len < 2 {
                    return Err(Error::Input("JPEG segment size".into()));
                }
                if [
                    0xc0, 0xc1, 0xc2, 0xc3, 0xc5, 0xc6, 0xc7, 0xc9, 0xca, 0xcb, 0xcd, 0xce, 0xcf,
                ]
                .contains(&marker)
                {
                    let v = h.bytes(len - 2)?;
                    if v.len() < 6 {
                        return Err(Error::Input("JPEG SOF".into()));
                    }
                    p.bits = v[0];
                    p.height = u32::from(u16::from_be_bytes([v[1], v[2]]));
                    p.width = u32::from(u16::from_be_bytes([v[3], v[4]]));
                    p.channels = v[5];
                    found = true;
                    if p.channels != 1 && p.channels != 3 {
                        return Err(Error::Unsupported(
                            "CMYK JPEG; requires sRGB/grayscale input".into(),
                        ));
                    }
                    if p.bits != 8 {
                        return Err(Error::Unsupported("Non-8-bit JPEG".into()));
                    }
                } else if marker == 0xe1 && len >= 8 {
                    if h.bytes(6)? == b"Exif\0\0" {
                        let exif = h.bytes(len - 8)?;
                        p.orientation =
                            Orientation::from_exif_chunk(&exif).map_or(1, Orientation::to_exif);
                    } else {
                        h.skip((len - 8) as u64)?;
                    }
                } else {
                    h.skip((len - 2) as u64)?;
                }
            }
            if !found {
                return Err(Error::Input("JPEG dimensions missing".into()));
            }
        }
        Format::Png => {
            h.bytes(8)?;
            let mut found = false;
            loop {
                let v = h.bytes(8)?;
                let n = be32(&v[..4]) as usize;
                let kind = &v[4..];
                if kind == b"IDAT" {
                    break;
                }
                if kind == b"IHDR" {
                    if n != 13 {
                        return Err(Error::Input("PNG IHDR".into()));
                    }
                    let v = h.bytes(13)?;
                    p.width = be32(&v[..4]);
                    p.height = be32(&v[4..8]);
                    p.bits = v[8].max(8);
                    p.channels = match v[9] {
                        0 => 1,
                        2 => 3,
                        3 => 4,
                        4 => 2,
                        6 => 4,
                        _ => return Err(Error::Input("PNG color type".into())),
                    };
                    found = true;
                } else if kind == b"acTL" {
                    return Err(Error::Unsupported("Animated PNG".into()));
                } else if kind == b"eXIf" {
                    let v = h.bytes(n)?;
                    p.orientation =
                        Orientation::from_exif_chunk(&v).map_or(1, Orientation::to_exif);
                } else {
                    h.skip(n as u64)?;
                }
                h.skip(4)?;
            }
            if !found {
                return Err(Error::Input("PNG dimensions missing".into()));
            }
        }
        Format::Webp => {
            h.bytes(12)?;
            let v = h.bytes(8)?;
            let kind = &v[..4];
            if kind == b"VP8X" {
                let v = h.bytes(10)?;
                if v[0] & 2 != 0 {
                    return Err(Error::Unsupported("Animated WebP".into()));
                }
                p.width = 1 + u32::from_le_bytes([v[4], v[5], v[6], 0]);
                p.height = 1 + u32::from_le_bytes([v[7], v[8], v[9], 0]);
            } else if kind == b"VP8L" {
                let v = h.bytes(5)?;
                if v[0] != 0x2f {
                    return Err(Error::Input("WebP VP8L".into()));
                }
                let n = u32::from_le_bytes([v[1], v[2], v[3], v[4]]);
                p.width = (n & 0x3fff) + 1;
                p.height = ((n >> 14) & 0x3fff) + 1;
            } else if kind == b"VP8 " {
                let v = h.bytes(10)?;
                if v[3..6] != [0x9d, 1, 0x2a] {
                    return Err(Error::Input("WebP VP8".into()));
                }
                p.width = u32::from(u16::from_le_bytes([v[6], v[7]]) & 0x3fff);
                p.height = u32::from(u16::from_le_bytes([v[8], v[9]]) & 0x3fff);
            } else {
                return Err(Error::Input("WebP header".into()));
            }
        }
        Format::Jxl => {
            let mut b = Vec::new();
            loop {
                if h.remaining == 0 {
                    return Err(Error::Limit("JXL header budget exceeded".into()));
                }
                let mut part = vec![0; h.remaining.min(4096) as usize];
                let n = h.r.read(&mut part)?;
                if n == 0 {
                    return Err(Error::Input("Incomplete JXL header".into()));
                }
                h.charge(n as u64)?;
                b.extend_from_slice(&part[..n]);
                if let Ok((w, ht, bits)) = jxl::header(&b, limits) {
                    p.width = w;
                    p.height = ht;
                    p.bits = bits;
                    break;
                }
            }
        }
        Format::Tiff => return crate::tiff_probe::probe(h.r, limits),
        Format::Pdf => return Ok(p),
        _ => return Err(Error::Unsupported("Use the matching engine probe".into())),
    }
    p.decoded_bytes(limits)?;
    Ok(p)
}
pub fn inspect_with_limits(path: &Path, limits: &ResourceLimits) -> Result<FileInfo> {
    inspect_with_cancel(path, limits, &std::sync::atomic::AtomicBool::new(false))
}
pub fn inspect_cancellable(
    path: &Path,
    cancel: &std::sync::atomic::AtomicBool,
) -> Result<FileInfo> {
    inspect_with_cancel(path, &ResourceLimits::current()?, cancel)
}
fn inspect_with_cancel(
    path: &Path,
    limits: &ResourceLimits,
    cancel: &std::sync::atomic::AtomicBool,
) -> Result<FileInfo> {
    if cancel.load(std::sync::atomic::Ordering::Acquire) {
        return Err(Error::Cancelled);
    }
    if path.is_dir() {
        return Ok(FileInfo {
            path: path.into(),
            format: Format::Folder,
            extension_mismatch: false,
            bytes: 0,
            width: 0,
            height: 0,
            orientation: 1,
            bits: 0,
            channels: 0,
            media: None,
        });
    }
    let mut file = std::fs::File::open(path)?;
    let bytes = file.metadata()?.len();
    let mut header = [0u8; 512];
    let count = file.read(&mut header)?;
    file.seek(SeekFrom::Start(0))?;
    if let Some(format) = crate::specialty::detect(path, &header[..count]) {
        return Ok(FileInfo {
            path: path.into(),
            format,
            bytes,
            width: 0,
            height: 0,
            orientation: 1,
            bits: 0,
            channels: 0,
            extension_mismatch: path
                .extension()
                .and_then(|e| e.to_str())
                .and_then(|e| Format::parse(e).ok())
                != Some(format),
            media: None,
        });
    }
    if magic(&header[..count]).is_err() {
        if let Some(format) = crate::documents::detect(path)? {
            return Ok(FileInfo {
                path: path.into(),
                format,
                extension_mismatch: path
                    .extension()
                    .and_then(|e| e.to_str())
                    .and_then(|e| Format::parse(e).ok())
                    != Some(format),
                bytes,
                width: 0,
                height: 0,
                orientation: 1,
                bits: 0,
                channels: 0,
                media: None,
            });
        }
        if let Some(format) = crate::data::detect(path)? {
            return Ok(FileInfo {
                path: path.into(),
                format,
                extension_mismatch: path
                    .extension()
                    .and_then(|e| e.to_str())
                    .and_then(|e| Format::parse(e).ok())
                    != Some(format),
                bytes,
                width: 0,
                height: 0,
                orientation: 1,
                bits: 0,
                channels: 0,
                media: None,
            });
        }
        if let Ok(format) = crate::archive::detect(path) {
            let extension = path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            return Ok(FileInfo {
                path: path.into(),
                format,
                extension_mismatch: !extension.ends_with(&format!(".{}", format.extension())),
                bytes,
                width: 0,
                height: 0,
                orientation: 1,
                bits: 0,
                channels: 0,
                media: None,
            });
        }
        if crate::media::looks_like_media(&header[..count]) {
            let manager = crate::external::EngineManager::new(
                crate::external::EngineManager::default_root()?,
            );
            let info = crate::media::probe(&manager, path, cancel)?;
            let format = info.detected_format()?;
            let width = info.video().and_then(|s| s.width).unwrap_or(0);
            let height = info.video().and_then(|s| s.height).unwrap_or(0);
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .and_then(|e| Format::parse(e).ok());
            return Ok(FileInfo {
                path: path.into(),
                format,
                bytes,
                width,
                height,
                orientation: 1,
                bits: 0,
                channels: info.audio().and_then(|s| s.channels).unwrap_or(0) as u8,
                extension_mismatch: ext != Some(format)
                    && !(format == Format::Alac && ext == Some(Format::M4a)),
                media: Some(info),
            });
        }
    }
    let p = probe(&mut file, limits)?;
    Ok(FileInfo {
        path: path.into(),
        format: p.format,
        extension_mismatch: path
            .extension()
            .and_then(|s| s.to_str())
            .and_then(|s| Format::parse(s).ok())
            != Some(p.format),
        bytes,
        width: p.width,
        height: p.height,
        orientation: p.orientation,
        bits: p.bits,
        channels: p.channels,
        media: None,
    })
}
pub fn inspect(path: &Path) -> Result<FileInfo> {
    inspect_with_limits(path, &ResourceLimits::current()?)
}
pub(crate) fn read_limited(path: &Path) -> Result<Vec<u8>> {
    let file = std::fs::File::open(path)?;
    if file.metadata()?.len() > MAX_BYTES {
        return Err(Error::Limit("Input limit is 512 MiB".into()));
    }
    let mut v = Vec::new();
    file.take(MAX_BYTES + 1).read_to_end(&mut v)?;
    if v.len() as u64 > MAX_BYTES {
        return Err(Error::Limit("Input limit is 512 MiB".into()));
    }
    Ok(v)
}
pub(crate) fn reader(b: &[u8]) -> Result<ImageReader<Cursor<&[u8]>>> {
    let mut r = ImageReader::new(Cursor::new(b)).with_guessed_format()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = None;
    limits.max_image_height = None;
    limits.max_alloc = Some(ResourceLimits::current()?.decoded_bytes);
    r.limits(limits);
    Ok(r)
}
pub(crate) fn decode(b: &[u8]) -> Result<image::DynamicImage> {
    crate::profile::timed(
        if magic(b)? == Format::Jxl {
            "decode.jxl"
        } else {
            "decode.raster"
        },
        || {
            if magic(b)? == Format::Jxl {
                jxl::decode(b)
            } else {
                let info = probe(&mut Cursor::new(b), &ResourceLimits::current()?)?;
                let mut decoder = reader(b)?
                    .into_decoder()
                    .map_err(|e| Error::Input(e.to_string()))?;
                let orientation = decoder
                    .orientation()
                    .map_err(|e| Error::Input(e.to_string()))?;
                info.decoded_bytes(&ResourceLimits::current()?)?;
                let mut image = image::DynamicImage::from_decoder(decoder)
                    .map_err(|e| Error::Input(e.to_string()))?;
                image.apply_orientation(orientation);
                Ok(image)
            }
        },
    )
}
