use crate::{Error, Format, JxlMode, Options, Result, detect, jxl};
use image::{DynamicImage, GenericImageView, ImageEncoder, codecs::jpeg::JpegEncoder};
use lopdf::{
    Document, Object, Stream,
    content::{Content, Operation},
    dictionary,
};
use std::io::Cursor;

pub(crate) fn white_rgb(image: &DynamicImage) -> image::RgbImage {
    image::RgbImage::from_fn(image.width(), image.height(), |x, y| {
        let p = image.get_pixel(x, y);
        let a = u32::from(p[3]);
        image::Rgb(std::array::from_fn(|i| {
            ((u32::from(p[i]) * a + 255 * (255 - a) + 127) / 255) as u8
        }))
    })
}
pub(crate) fn run(
    engine: &str,
    inputs: &[Vec<u8>],
    to: Format,
    o: &Options,
) -> Result<(Vec<u8>, bool, Option<DynamicImage>)> {
    let first = inputs
        .first()
        .ok_or_else(|| Error::Usage("No input".into()))?;
    if engine == "pdf" {
        return Ok((
            pdf(inputs, o.dpi)?,
            inputs
                .iter()
                .all(|b| detect::magic(b).is_ok_and(|f| f == Format::Jpeg)),
            None,
        ));
    }
    let src = detect::magic(first)?;
    if to == Format::Jxl && src == Format::Jpeg && o.jxl_mode == JxlMode::Reconstruction {
        if o.metadata == crate::metadata::MetadataMode::Strip {
            return Err(Error::Unsupported("JPEG reconstruction preserves the complete original bitstream; choose pixel_lossless/lossy to strip metadata".into()));
        }
        return Ok((jxl::encode_reconstruction(first, o)?, true, None));
    }
    let image = detect::decode(first)?;
    let metadata = crate::metadata::normalized(first, o.metadata)?;
    if to == Format::Jxl {
        return Ok((
            jxl::encode(first, &image, src == Format::Jpeg, o)?,
            o.lossless
                || o.jxl_mode == JxlMode::PixelLossless
                || (src == Format::Jpeg && o.jxl_mode == JxlMode::Reconstruction),
            Some(image),
        ));
    }
    if src == Format::Jxl && to == Format::Jpeg && o.metadata == crate::metadata::MetadataMode::Keep
    {
        match jxl::reconstruct(first) {
            Ok(v) => return Ok((v, true, None)),
            Err(Error::Unsupported(_)) => {}
            Err(e) => return Err(e),
        }
    }
    let (bytes, lossless) = match to {
        Format::Png | Format::Tiff => {
            let mut v = Cursor::new(Vec::new());
            if to == Format::Tiff {
                let mut encoder = image::codecs::tiff::TiffEncoder::new(&mut v);
                crate::metadata::set(&mut encoder, &metadata, false)?;
                encoder
                    .write_image(
                        image.as_bytes(),
                        image.width(),
                        image.height(),
                        image.color().into(),
                    )
                    .map_err(|e| Error::Input(e.to_string()))?;
            } else {
                let mut encoder = image::codecs::png::PngEncoder::new(&mut v);
                crate::metadata::set(&mut encoder, &metadata, true)?;
                encoder
                    .write_image(
                        image.as_bytes(),
                        image.width(),
                        image.height(),
                        image.color().into(),
                    )
                    .map_err(|e| Error::Input(e.to_string()))?;
            }
            Ok((v.into_inner(), true))
        }
        Format::Jpeg => {
            let rgb = white_rgb(&image);
            let mut v = Vec::new();
            let mut encoder = JpegEncoder::new_with_quality(&mut v, o.quality);
            crate::metadata::set(&mut encoder, &metadata, true)?;
            encoder
                .encode(
                    rgb.as_raw(),
                    rgb.width(),
                    rgb.height(),
                    image::ExtendedColorType::Rgb8,
                )
                .map_err(|e| Error::Input(e.to_string()))?;
            Ok((v, false))
        }
        Format::Webp => {
            if image.color().bits_per_pixel() / u16::from(image.color().channel_count()) > 8
                && o.lossless
            {
                return Err(Error::Unsupported(
                    "16-bit to WebP is not lossless; choose PNG/JXL".into(),
                ));
            }
            Ok((
                crate::metadata::webp(crate::webp::encode(&image.to_rgba8(), o)?, &metadata)?,
                o.lossless,
            ))
        }
        _ => Err(Error::Unsupported(format!("{engine}: {to:?}"))),
    }?;
    Ok((bytes, lossless, Some(image)))
}
pub(crate) fn pdf(inputs: &[Vec<u8>], dpi: f32) -> Result<Vec<u8>> {
    let mut doc = Document::with_version("1.7");
    let pages_id = doc.new_object_id();
    let mut kids = Vec::new();
    for b in inputs {
        let info = detect::probe(&mut Cursor::new(b), &crate::ResourceLimits::current()?)?;
        let jpeg = info.format == Format::Jpeg;
        let (w, h) = if jpeg {
            (info.width, info.height)
        } else {
            info.display_dimensions()
        };
        let stream = if jpeg {
            let gray = info.channels == 1;
            Stream::new(
                dictionary! {"Type"=>"XObject","Subtype"=>"Image","Width"=>w,"Height"=>h,"ColorSpace"=>if gray{"DeviceGray"}else{"DeviceRGB"},"BitsPerComponent"=>8,"Filter"=>"DCTDecode"},
                b.clone(),
            )
        } else {
            Stream::new(
                dictionary! {"Type"=>"XObject","Subtype"=>"Image","Width"=>w,"Height"=>h,"ColorSpace"=>"DeviceRGB","BitsPerComponent"=>8},
                white_rgb(&detect::decode(b)?).into_raw(),
            )
        };
        let image_id = doc.add_object(stream);
        let raw_w = w as f32 * 72.0 / dpi;
        let raw_h = h as f32 * 72.0 / dpi;
        let orientation = if jpeg { info.orientation } else { 1 };
        let (pw, ph) = if matches!(orientation, 5..=8) {
            (raw_h, raw_w)
        } else {
            (raw_w, raw_h)
        };
        let matrix = pdf_matrix(raw_w, raw_h, orientation);
        let content = Content {
            operations: vec![
                Operation::new("q", vec![]),
                Operation::new("cm", matrix.into_iter().map(Object::from).collect()),
                Operation::new("Do", vec![Object::Name(b"Im0".to_vec())]),
                Operation::new("Q", vec![]),
            ],
        }
        .encode()
        .map_err(|e| Error::Input(e.to_string()))?;
        let content_id = doc.add_object(Stream::new(dictionary! {}, content));
        let page=doc.add_object(dictionary!{"Type"=>"Page","Parent"=>pages_id,"MediaBox"=>vec![0.into(),0.into(),pw.into(),ph.into()],"Resources"=>dictionary!{"XObject"=>dictionary!{"Im0"=>image_id}},"Contents"=>content_id});
        kids.push(page.into());
    }
    let count = kids.len() as i64;
    doc.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {"Type"=>"Pages","Kids"=>kids,"Count"=>count}),
    );
    let root = doc.add_object(dictionary! {"Type"=>"Catalog","Pages"=>pages_id});
    doc.trailer.set("Root", root);
    let mut out = Vec::new();
    doc.save_to(&mut out)?;
    Ok(out)
}
pub(crate) fn verify(
    b: &[u8],
    source: &[Vec<u8>],
    to: Format,
    lossless: bool,
    o: &Options,
    cached: Option<&DynamicImage>,
) -> Result<()> {
    if detect::magic(b)? != to {
        return Err(Error::Verification("Output type".into()));
    }
    if to == Format::Pdf {
        let pdf = Document::load_mem(b).map_err(|e| Error::Verification(e.to_string()))?;
        let pages = pdf.get_pages();
        if pages.len() != source.len() {
            return Err(Error::Verification("PDF page count".into()));
        }
        for ((_, id), src) in pages.iter().zip(source) {
            let page = pdf
                .get_dictionary(*id)
                .map_err(|e| Error::Verification(e.to_string()))?;
            let mb = page
                .get(b"MediaBox")
                .and_then(Object::as_array)
                .map_err(|e| Error::Verification(e.to_string()))?;
            let info = detect::probe(&mut Cursor::new(src), &crate::ResourceLimits::current()?)?;
            // Validate the source codestream, not merely its JPEG header.
            let image = detect::decode(src)?;
            let (width, height) = info.display_dimensions();
            if image.dimensions() != (width, height) {
                return Err(Error::Verification("Oriented dimensions".into()));
            }
            let pw = mb[2]
                .as_float()
                .map_err(|e| Error::Verification(e.to_string()))?;
            let ph = mb[3]
                .as_float()
                .map_err(|e| Error::Verification(e.to_string()))?;
            if (pw - width as f32 * 72.0 / o.dpi).abs() > 0.01
                || (ph - height as f32 * 72.0 / o.dpi).abs() > 0.01
            {
                return Err(Error::Verification("PDF page size".into()));
            }
        }
        return Ok(());
    }
    if lossless
        && to == Format::Jxl
        && detect::magic(&source[0])? == Format::Jpeg
        && o.jxl_mode == JxlMode::Reconstruction
    {
        let restored = jxl::reconstruct(b)?;
        use sha2::{Digest, Sha256};
        let matches = crate::profile::timed("verify.sha256", || {
            Sha256::digest(&restored) == Sha256::digest(&source[0])
        });
        if !matches {
            return Err(Error::Verification("JPEG SHA-256".into()));
        }
        return Ok(());
    }
    if lossless && to == Format::Jpeg && detect::magic(&source[0])? == Format::Jxl {
        use sha2::{Digest, Sha256};
        if Sha256::digest(b) != Sha256::digest(jxl::reconstruct(&source[0])?) {
            return Err(Error::Verification("JPEG reconstruction SHA-256".into()));
        }
        return Ok(());
    }
    crate::metadata::verify(&source[0], b, to, o.metadata)?;
    let decoded = detect::decode(b)?;
    let owned = if cached.is_none() {
        Some(detect::decode(&source[0])?)
    } else {
        None
    };
    let original = cached
        .or(owned.as_ref())
        .ok_or_else(|| Error::Verification("Source pixel buffer missing".into()))?;
    if decoded.dimensions() != original.dimensions() {
        return Err(Error::Verification("Image dimensions".into()));
    }
    if lossless
        && !crate::profile::timed("verify.pixel_compare", || {
            crate::pixels_equal(&decoded, original)
        })
    {
        return Err(Error::Verification("Pixel equality".into()));
    }
    Ok(())
}
fn pdf_matrix(w: f32, h: f32, orientation: u8) -> [f32; 6] {
    match orientation {
        2 => [-w, 0.0, 0.0, h, w, 0.0],
        3 => [-w, 0.0, 0.0, -h, w, h],
        4 => [w, 0.0, 0.0, -h, 0.0, h],
        5 => [0.0, -w, -h, 0.0, h, w],
        6 => [0.0, -w, h, 0.0, 0.0, w],
        7 => [0.0, w, h, 0.0, 0.0, 0.0],
        8 => [0.0, w, -h, 0.0, h, 0.0],
        _ => [w, 0.0, 0.0, h, 0.0, 0.0],
    }
}
