use crate::{Error, Format, Probe, ResourceLimits, Result};
use image::ImageDecoder;
use std::io::{BufReader, Read, Seek, SeekFrom};
struct Bounded<'a, R> {
    r: &'a mut R,
    left: u64,
}
impl<R: Read> Read for Bounded<'_, R> {
    fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
        if self.left == 0 {
            return Err(std::io::Error::other("TIFF metadata read budget"));
        }
        let take = b.len().min(self.left as usize);
        let n = self.r.read(&mut b[..take])?;
        self.left -= n as u64;
        Ok(n)
    }
}
impl<R: Seek> Seek for Bounded<'_, R> {
    fn seek(&mut self, pos: SeekFrom) -> std::io::Result<u64> {
        self.r.seek(pos)
    }
}
pub fn probe<R: Read + Seek>(reader: &mut R, limits: &ResourceLimits) -> Result<Probe> {
    reader.seek(SeekFrom::Start(0))?;
    let mut h = [0u8; 8];
    reader.read_exact(&mut h)?;
    let little = &h[..2] == b"II";
    let word = |b: [u8; 4]| {
        if little {
            u32::from_le_bytes(b)
        } else {
            u32::from_be_bytes(b)
        }
    };
    let ifd = word([h[4], h[5], h[6], h[7]]);
    reader.seek(SeekFrom::Start(u64::from(ifd)))?;
    let mut b = [0u8; 2];
    reader.read_exact(&mut b)?;
    let count = if little {
        u16::from_le_bytes(b)
    } else {
        u16::from_be_bytes(b)
    };
    if count > 4096 {
        return Err(Error::Limit("TIFF IFD entries".into()));
    }
    reader.seek(SeekFrom::Current(i64::from(count) * 12))?;
    let mut next = [0u8; 4];
    reader.read_exact(&mut next)?;
    if word(next) != 0 {
        return Err(Error::Unsupported(
            "Multipage TIFF is not supported yet".into(),
        ));
    }
    reader.seek(SeekFrom::Start(0))?;
    let bounded = Bounded {
        r: reader,
        left: limits.header_bytes,
    };
    let mut decoder =
        image::ImageReader::with_format(BufReader::new(bounded), image::ImageFormat::Tiff)
            .into_decoder()
            .map_err(|e| Error::Input(e.to_string()))?;
    let (w, h) = decoder.dimensions();
    let color = decoder.color_type();
    let orientation = decoder
        .orientation()
        .map_err(|e| Error::Input(e.to_string()))?
        .to_exif();
    let bits = (color.bits_per_pixel() / u16::from(color.channel_count())) as u8;
    limits.estimate(w, h, 4, bits)?;
    Ok(Probe {
        format: Format::Tiff,
        width: w,
        height: h,
        orientation,
        bits,
        channels: color.channel_count(),
    })
}
