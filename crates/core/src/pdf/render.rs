use crate::{Conversion, Error, Format, Request, Result, external::*, staging};
use pdfium_render::prelude::*;
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
};
static RENDER: Mutex<()> = Mutex::new(());
fn err(e: impl ToString) -> Error {
    Error::Input(format!("PDFium: {}", e.to_string()))
}
fn library(manager: &EngineManager) -> Result<Pdfium> {
    match Pdfium::bind_to_library(manager.require(EngineId::Pdfium)?) {
        Ok(bindings) => Ok(Pdfium::new(bindings)),
        // pdfium-render 0.9 owns one process-wide binding; Default reuses it.
        Err(PdfiumError::PdfiumLibraryBindingsAlreadyInitialized) => Ok(Pdfium::default()),
        Err(e) => Err(err(e)),
    }
}
pub fn available(manager: &EngineManager) -> Result<()> {
    let _lock = RENDER.lock().map_err(err)?;
    let _pdfium = library(manager)?;
    Ok(())
}
pub fn text(manager: &EngineManager, input: &Path, pages: &[u32]) -> Result<String> {
    text_cancellable(manager, input, pages, &AtomicBool::new(false))
}
pub fn text_cancellable(
    manager: &EngineManager,
    input: &Path,
    pages: &[u32],
    cancel: &AtomicBool,
) -> Result<String> {
    if cancel.load(Ordering::Acquire) {
        return Err(Error::Cancelled);
    }
    let _lock = crate::operations::lock_cancellable(&RENDER, cancel)?;
    let pdfium = library(manager)?;
    let doc = pdfium.load_pdf_from_file(input, None).map_err(err)?;
    let count = u32::try_from(doc.pages().len()).map_err(err)?;
    if count > 10000 {
        return Err(Error::Limit("PDF limit is 10000 pages".into()));
    }
    let order = if pages.is_empty() {
        (1..=count).collect::<Vec<_>>()
    } else {
        pages.to_vec()
    };
    let mut output = String::new();
    for page in order {
        if cancel.load(Ordering::Acquire) {
            return Err(Error::Cancelled);
        }
        if page == 0 || page > count {
            return Err(Error::Usage("PDF page range".into()));
        }
        let p = doc.pages().get((page - 1) as i32).map_err(err)?;
        let t = p.text().map_err(err)?.all();
        if output.len() + t.len() > 32 * 1024 * 1024 {
            return Err(Error::Limit("PDF text limit is 32 MiB".into()));
        }
        output.push_str(&t);
        if !t.is_empty() {
            output.push('\n');
        }
    }
    Ok(output)
}
pub fn render(
    manager: &EngineManager,
    input: &Path,
    output: &Path,
    to: Format,
    pages: &[u32],
    dpi: f32,
    cancel: &AtomicBool,
) -> Result<Vec<PathBuf>> {
    if !matches!(to, Format::Png | Format::Jpeg | Format::Tiff)
        || !dpi.is_finite()
        || !(36.0..=1200.0).contains(&dpi)
    {
        return Err(Error::Usage(
            "PDF render: PNG/JPEG/TIFF, DPI 36–1200".into(),
        ));
    }
    let _lock = crate::operations::lock_cancellable(&RENDER, cancel)?;
    let pdfium = library(manager)?;
    let doc = pdfium.load_pdf_from_file(input, None).map_err(err)?;
    fs::create_dir_all(output)?;
    let count = u32::try_from(doc.pages().len()).map_err(err)?;
    if count > 10000 {
        return Err(Error::Limit("PDF limit is 10000 pages".into()));
    }
    let order = if pages.is_empty() {
        (1..=count).collect::<Vec<_>>()
    } else {
        pages.to_vec()
    };
    if order.len() > 10000 {
        return Err(Error::Limit("PDF limit is 10000 pages".into()));
    }
    let mut paths = Vec::new();
    for (index, number) in order.into_iter().enumerate() {
        if cancel.load(Ordering::Acquire) {
            return Err(Error::Cancelled);
        }
        if number == 0 || number > count {
            return Err(Error::Usage("PDF page range".into()));
        }
        let page = doc.pages().get((number - 1) as i32).map_err(err)?;
        let width = (page.width().value * dpi / 72.0).round() as u32;
        let height = (page.height().value * dpi / 72.0).round() as u32;
        let expected = crate::ResourceLimits::current()?.estimate(width, height, 4, 8)?;
        if fs2::available_space(output)? < expected + 16 * 1024 * 1024 {
            return Err(Error::Io(std::io::Error::other("Disk space")));
        }
        let bitmap = page
            .render_with_config(
                &PdfRenderConfig::new()
                    .set_target_width(width as i32)
                    .set_target_height(height as i32)
                    .render_form_data(true),
            )
            .map_err(err)?;
        let image = bitmap.as_image().map_err(err)?;
        let path = output.join(format!("page-{:04}.{}", index + 1, to.extension()));
        let format = match to {
            Format::Png => image::ImageFormat::Png,
            Format::Jpeg => image::ImageFormat::Jpeg,
            _ => image::ImageFormat::Tiff,
        };
        if to == Format::Jpeg {
            image
                .to_rgb8()
                .save_with_format(&path, format)
                .map_err(err)?;
        } else {
            image.save_with_format(&path, format).map_err(err)?;
        }
        let reopened = image::open(&path).map_err(err)?;
        if reopened.width() != width || reopened.height() != height {
            return Err(Error::Verification("PDF render dimensions".into()));
        }
        paths.push(path);
    }
    Ok(paths)
}
pub fn convert_render_request(req: &Request, cancel: &AtomicBool) -> Result<Conversion> {
    if req.inputs.len() != 1 {
        return Err(Error::Usage("PDF rendering requires one input".into()));
    }
    let input = &req.inputs[0];
    let manager = EngineManager::new(EngineManager::default_root()?);
    super::load(input)?;
    fs::create_dir_all(&req.output_dir)?;
    let input_bytes = fs::metadata(input)?.len();
    let output_bytes;
    let (output, skipped) = if req.to == Format::Txt {
        let value = text_cancellable(&manager, input, &req.options.pdf.pages, cancel)?;
        let stage = staging::FileStage::new(&req.output_dir)?;
        fs::File::options()
            .write(true)
            .open(stage.path())?
            .write_all(value.as_bytes())?;
        let reopened = fs::read_to_string(stage.path())?;
        if reopened != value {
            return Err(Error::Verification("PDF text output".into()));
        }
        output_bytes = value.len() as u64;
        let dest = req.output_dir.join(req.output_name("txt")?);
        stage.publish(&dest, req.conflict, &req.inputs, cancel)?
    } else {
        let stage = tempfile::Builder::new()
            .prefix(".convertine-render-")
            .tempdir_in(&req.output_dir)?;
        let paths = render(
            &manager,
            input,
            stage.path(),
            req.to,
            &req.options.pdf.pages,
            req.options.dpi,
            cancel,
        )?;
        output_bytes = paths
            .iter()
            .map(fs::metadata)
            .collect::<std::io::Result<Vec<_>>>()?
            .iter()
            .map(|m| m.len())
            .sum();
        let dest = req.output_dir.join(staging::output_name(
            input,
            &format!("{}-pages", req.to.extension()),
        )?);
        staging::publish_directory(stage, &dest, req.conflict, &req.inputs, cancel)?
    };
    Ok(Conversion {
        output,
        input_bytes,
        output_bytes,
        skipped,
        lossless: false,
        message:
            "PDFium output reopened and verified; PDF layout is preserved only in raster images."
                .into(),
    })
}
