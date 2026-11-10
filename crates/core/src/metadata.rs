use crate::{Error, Format, Result};
use image::{ImageDecoder, ImageEncoder};
use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MetadataMode {
    #[default]
    Keep,
    Strip,
}
#[derive(Default)]
pub struct ImageMetadata {
    pub icc: Option<Vec<u8>>,
    pub exif: Option<Vec<u8>>,
}
fn err(e: impl ToString) -> Error {
    Error::Input(e.to_string())
}
pub fn read(bytes: &[u8]) -> Result<ImageMetadata> {
    let format = crate::magic(bytes)?;
    let data = if format == Format::Tiff {
        // Read the bounded IFD tag directly; image's TIFF metadata API can omit it.
        ImageMetadata {
            icc: tiff_icc(bytes)?,
            exif: None,
        }
    } else if format == Format::Jxl {
        ImageMetadata {
            icc: Some(crate::jxl::icc(bytes)?),
            exif: jxl_exif(bytes)?,
        }
    } else {
        let mut decoder = crate::detect::reader(bytes)?.into_decoder().map_err(err)?;
        ImageMetadata {
            icc: decoder.icc_profile().map_err(err)?,
            exif: decoder.exif_metadata().map_err(err)?,
        }
    };
    if data.icc.as_ref().is_some_and(|v| v.len() > 4 * 1024 * 1024)
        || data
            .exif
            .as_ref()
            .is_some_and(|v| v.len() > 4 * 1024 * 1024)
    {
        return Err(Error::Limit("Image metadata 4 MiB per field".into()));
    }
    Ok(data)
}
pub(crate) fn normalized(bytes: &[u8], mode: MetadataMode) -> Result<ImageMetadata> {
    if mode == MetadataMode::Strip {
        return Ok(ImageMetadata::default());
    }
    let mut m = read(bytes)?;
    if let Some(v) = &mut m.exif {
        let offset = if v.starts_with(b"Exif\0\0") { 6 } else { 0 };
        let t = &mut v[offset..];
        if t.len() >= 8 {
            let le = &t[..2] == b"II";
            if le || &t[..2] == b"MM" {
                let u16at = |b: &[u8]| {
                    if le {
                        u16::from_le_bytes([b[0], b[1]])
                    } else {
                        u16::from_be_bytes([b[0], b[1]])
                    }
                };
                let n = if le {
                    u32::from_le_bytes(t[4..8].try_into().map_err(err)?)
                } else {
                    u32::from_be_bytes(t[4..8].try_into().map_err(err)?)
                } as usize;
                if n + 2 <= t.len() {
                    let count = u16at(&t[n..n + 2]) as usize;
                    for i in 0..count {
                        let at = n + 2 + i * 12;
                        if at + 12 > t.len() {
                            break;
                        }
                        if u16at(&t[at..at + 2]) == 0x112 && u16at(&t[at + 2..at + 4]) == 3 {
                            t[at + 8..at + 10].copy_from_slice(&if le {
                                1u16.to_le_bytes()
                            } else {
                                1u16.to_be_bytes()
                            });
                        }
                    }
                }
            }
        }
    }
    Ok(m)
}
pub(crate) fn set(encoder: &mut impl ImageEncoder, m: &ImageMetadata, exif: bool) -> Result<()> {
    if let Some(icc) = &m.icc {
        encoder.set_icc_profile(icc.clone()).map_err(err)?;
    }
    if exif && let Some(exif) = &m.exif {
        encoder.set_exif_metadata(exif.clone()).map_err(err)?;
    }
    Ok(())
}
pub(crate) fn webp(bytes: Vec<u8>, m: &ImageMetadata) -> Result<Vec<u8>> {
    if m.icc.is_none() && m.exif.is_none() {
        return Ok(bytes);
    }
    if bytes.len() < 20 {
        return Err(err("WebP metadata header"));
    }
    let info = crate::probe(
        &mut std::io::Cursor::new(&bytes),
        &crate::ResourceLimits::current()?,
    )?;
    let mut chunks = Vec::new();
    let mut alpha = false;
    let mut pos = 12;
    while pos + 8 <= bytes.len() {
        let size = u32::from_le_bytes(bytes[pos + 4..pos + 8].try_into().map_err(err)?) as usize;
        let end = pos + 8 + size;
        if end > bytes.len() {
            return Err(err("WebP chunk size"));
        }
        let kind = &bytes[pos..pos + 4];
        if kind == b"ALPH" {
            alpha = true;
        }
        if kind == b"VP8L" && size >= 5 {
            alpha |= (bytes[pos + 12] & 0x10) != 0;
        }
        if kind != b"VP8X" && kind != b"ICCP" && kind != b"EXIF" {
            chunks.extend_from_slice(&bytes[pos..end + (size % 2)]);
        }
        pos = end + size % 2;
    }
    let mut out = b"RIFF\0\0\0\0WEBP".to_vec();
    fn chunk(out: &mut Vec<u8>, kind: &[u8], v: &[u8]) {
        out.extend_from_slice(kind);
        out.extend_from_slice(&(v.len() as u32).to_le_bytes());
        out.extend_from_slice(v);
        if v.len() % 2 == 1 {
            out.push(0);
        }
    }
    let mut vp8x = [0u8; 10];
    vp8x[0] = if alpha { 0x10 } else { 0 }
        | if m.icc.is_some() { 0x20 } else { 0 }
        | if m.exif.is_some() { 0x08 } else { 0 };
    vp8x[4..7].copy_from_slice(&(info.width - 1).to_le_bytes()[..3]);
    vp8x[7..10].copy_from_slice(&(info.height - 1).to_le_bytes()[..3]);
    chunk(&mut out, b"VP8X", &vp8x);
    if let Some(icc) = &m.icc {
        chunk(&mut out, b"ICCP", icc);
    }
    out.extend(chunks);
    if let Some(exif) = &m.exif {
        chunk(&mut out, b"EXIF", exif);
    }
    let size = u32::try_from(out.len() - 8).map_err(err)?;
    out[4..8].copy_from_slice(&size.to_le_bytes());
    Ok(out)
}
fn jxl_exif(bytes: &[u8]) -> Result<Option<Vec<u8>>> {
    if !bytes.starts_with(b"\0\0\0\x0cJXL \r\n\x87\n") {
        return Ok(None);
    }
    let mut p = 12;
    while p + 8 <= bytes.len() {
        let mut size = u32::from_be_bytes(bytes[p..p + 4].try_into().map_err(err)?) as usize;
        let kind = &bytes[p + 4..p + 8];
        let mut header = 8;
        if size == 1 {
            if p + 16 > bytes.len() {
                return Err(err("JXL extended box"));
            }
            size = usize::try_from(u64::from_be_bytes(
                bytes[p + 8..p + 16].try_into().map_err(err)?,
            ))
            .map_err(err)?;
            header = 16;
        } else if size == 0 {
            size = bytes.len() - p;
        }
        if size < header || size > bytes.len() - p {
            return Err(err("JXL box size"));
        }
        if kind == b"Exif" {
            let b = &bytes[p + header..p + size];
            if b.len() < 4 || b.len() > 4 * 1024 * 1024 {
                return Err(Error::Limit("JXL EXIF box".into()));
            }
            let offset = u32::from_be_bytes(b[..4].try_into().map_err(err)?) as usize + 4;
            if offset > b.len() {
                return Err(err("JXL EXIF offset"));
            }
            return Ok(Some(b[offset..].to_vec()));
        }
        p += size;
    }
    Ok(None)
}
pub(crate) fn verify(input: &[u8], output: &[u8], to: Format, mode: MetadataMode) -> Result<()> {
    let expected = normalized(input, mode)?;
    let actual = read(output)?;
    if expected.icc.is_some() && expected.icc != actual.icc
        || to != Format::Tiff && expected.exif.is_some() && expected.exif != actual.exif
    {
        return Err(Error::Verification(format!(
            "ICC/EXIF {to:?}: ICC equal {}, EXIF equal {} (lengths {:?}/{:?})",
            expected.icc == actual.icc,
            expected.exif == actual.exif,
            expected.icc.as_ref().map(Vec::len),
            actual.icc.as_ref().map(Vec::len)
        )));
    }
    Ok(())
}
fn tiff_icc(bytes: &[u8]) -> Result<Option<Vec<u8>>> {
    let le = bytes.starts_with(b"II");
    let number = |at: usize, n: usize| -> Result<u32> {
        let b = bytes
            .get(at..at + n)
            .ok_or_else(|| err("TIFF metadata offset"))?;
        Ok(if n == 2 {
            u32::from(if le {
                u16::from_le_bytes([b[0], b[1]])
            } else {
                u16::from_be_bytes([b[0], b[1]])
            })
        } else if le {
            u32::from_le_bytes([b[0], b[1], b[2], b[3]])
        } else {
            u32::from_be_bytes([b[0], b[1], b[2], b[3]])
        })
    };
    let ifd = number(4, 4)? as usize;
    let count = number(ifd, 2)? as usize;
    if count > 4096 {
        return Err(Error::Limit("TIFF metadata tags".into()));
    }
    for i in 0..count {
        let at = ifd + 2 + i * 12;
        if number(at, 2)? == 0x8773 {
            let size = number(at + 4, 4)? as usize;
            if size > 4 * 1024 * 1024 {
                return Err(Error::Limit("TIFF ICC".into()));
            }
            let offset = if size <= 4 {
                at + 8
            } else {
                number(at + 8, 4)? as usize
            };
            return Ok(Some(
                bytes
                    .get(offset..offset + size)
                    .ok_or_else(|| err("TIFF ICC offset"))?
                    .to_vec(),
            ));
        }
    }
    Ok(None)
}
