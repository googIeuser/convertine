mod adapters;
mod text_pdf;
use crate::{
    Capability, Conversion, Error, Fidelity, Format, OutputShape, Registry, Request, Result,
    external::*, staging,
};
pub use adapters::profile as security_profile;
pub use adapters::{libreoffice_args, pandoc_args};
use std::{fs, io::Read, path::Path, sync::atomic::AtomicBool, time::Duration};
fn err(e: impl ToString) -> Error {
    Error::Input(e.to_string())
}
pub fn detect(path: &Path) -> Result<Option<Format>> {
    let mut file = fs::File::open(path)?;
    let mut b = Vec::new();
    file.by_ref().take(4096).read_to_end(&mut b)?;
    if b.starts_with(b"PK\x03\x04") {
        let mut z = zip::ZipArchive::new(file).map_err(err)?;
        if z.by_name("word/document.xml").is_ok() {
            return Ok(Some(Format::Docx));
        }
        if z.by_name("ppt/presentation.xml").is_ok() {
            return Ok(Some(Format::Pptx));
        }
        if let Ok(mut e) = z.by_name("mimetype") {
            let mut mime = String::new();
            e.by_ref().take(256).read_to_string(&mut mime)?;
            if mime == "application/vnd.oasis.opendocument.text" {
                return Ok(Some(Format::Odt));
            }
        }
        return Ok(None);
    }
    if b.starts_with(&[0xd0, 0xcf, 0x11, 0xe0, 0xa1, 0xb1, 0x1a, 0xe1]) {
        let c = cfb::open(path).map_err(err)?;
        return Ok(if c.is_stream("WordDocument") {
            Some(Format::Doc)
        } else {
            None
        });
    }
    if b.starts_with(b"{\\rtf") {
        return Ok(Some(Format::Rtf));
    }
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    let text: std::borrow::Cow<'_, str> = match std::str::from_utf8(&b) {
        Ok(text) => text.into(),
        Err(e) if e.error_len().is_none() => std::str::from_utf8(&b[..e.valid_up_to()])
            .map_err(err)?
            .into(),
        // Plain .txt may be legacy ANSI; TXT→PDF decodes it strictly later.
        Err(_) if ext.eq_ignore_ascii_case("txt") => {
            encoding_rs::WINDOWS_1254.decode_without_bom_handling(&b).0
        }
        Err(_) => return Ok(None),
    };
    let lower = text
        .trim_start_matches('\u{feff}')
        .trim_start()
        .to_ascii_lowercase();
    if lower.starts_with("<!doctype html") || lower.starts_with("<html") {
        return Ok(Some(Format::Html));
    }
    if ["md", "markdown", "txt"]
        .iter()
        .any(|s| ext.eq_ignore_ascii_case(s))
        && !text
            .chars()
            .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t' | '\u{feff}'))
    {
        return Ok(Some(if ext.eq_ignore_ascii_case("txt") {
            Format::Txt
        } else {
            Format::Markdown
        }));
    }
    Ok(None)
}
const OFFICE: &[(Format, Format)] = &[
    (Format::Docx, Format::Pdf),
    (Format::Doc, Format::Pdf),
    (Format::Odt, Format::Pdf),
    (Format::Rtf, Format::Pdf),
    (Format::Pptx, Format::Pdf),
    (Format::Xlsx, Format::Pdf),
    (Format::Docx, Format::Odt),
    (Format::Odt, Format::Docx),
    (Format::Doc, Format::Docx),
    (Format::Rtf, Format::Docx),
    (Format::Pdf, Format::Docx),
    (Format::Html, Format::Pdf),
    (Format::Txt, Format::Odt),
];
const PANDOC: &[(Format, Format)] = &[
    (Format::Markdown, Format::Docx),
    (Format::Docx, Format::Markdown),
    (Format::Markdown, Format::Html),
    (Format::Html, Format::Markdown),
    (Format::Docx, Format::Html),
    (Format::Docx, Format::Txt),
];
impl Registry {
    pub fn documents(mut self, manager: &EngineManager) -> Self {
        for (id, pairs) in [(EngineId::Libreoffice, OFFICE), (EngineId::Pandoc, PANDOC)] {
            if manager.resolve(id).ok().flatten().is_none() {
                continue;
            }
            for &(source, target) in pairs {
                self.capabilities.push(Capability{source,target,engine_id:if id==EngineId::Pandoc{"pandoc"}else{"libreoffice"},required_deps:if id==EngineId::Pandoc{"Pandoc (external GPL process)"}else{"LibreOffice (external process)"},lossless_class:Fidelity::Lossy,metadata:"Document semantics/layout may change; macros never intentionally executed",resource_class:"isolated profile; bounded external process, 180s timeout",animation:false,multipage:true,params:vec![],output_shape:OutputShape::File,limitations:"Requires installed tool; adapter tests only on this machine. PDF→DOCX layout fidelity not guaranteed. No macros/filters, isolated LibreOffice profile.",cost:4});
            }
        }
        self.specialty(manager)
    }
    pub fn with_documents(manager: &EngineManager) -> Self {
        Self::default().documents(manager)
    }
}
fn verify(path: &Path, format: Format, cancel: &AtomicBool) -> Result<()> {
    if fs::metadata(path)?.len() > 512 * 1024 * 1024 {
        return Err(Error::Limit("Document output 512 MiB".into()));
    }
    match format {
        Format::Pdf => {
            crate::pdf::load(path)?;
        }
        Format::Docx | Format::Odt => {
            let mut zip = zip::ZipArchive::new(fs::File::open(path)?).map_err(err)?;
            let mut entry = zip
                .by_name(if format == Format::Docx {
                    "word/document.xml"
                } else {
                    "content.xml"
                })
                .map_err(err)?;
            if entry.size() > 64 * 1024 * 1024 {
                return Err(Error::Limit("Document XML 64 MiB".into()));
            }
            let mut bytes = Vec::new();
            crate::bounded::read(&mut entry, &mut bytes, 64 * 1024 * 1024)?;
            let text = String::from_utf8(bytes).map_err(err)?;
            let mut reader = quick_xml::Reader::from_str(&text);
            loop {
                if cancel.load(std::sync::atomic::Ordering::Acquire) {
                    return Err(Error::Cancelled);
                }
                match reader.read_event().map_err(err)? {
                    quick_xml::events::Event::DocType(_) => {
                        return Err(Error::Unsupported("Document DTD".into()));
                    }
                    quick_xml::events::Event::Eof => break,
                    _ => {}
                }
            }
        }
        Format::Html | Format::Markdown | Format::Txt => {
            let text = fs::read_to_string(path)?;
            if format == Format::Markdown {
                let _ = pulldown_cmark::Parser::new(&text).count();
            }
            if format == Format::Html {
                let _ = html5gum::Tokenizer::new(&text).count();
            }
        }
        _ => return Err(Error::Unsupported("Document verification".into())),
    }
    Ok(())
}
pub fn convert_with_manager(
    req: &Request,
    manager: &EngineManager,
    cancel: &AtomicBool,
) -> Result<Conversion> {
    if req.inputs.len() != 1 {
        return Err(Error::Usage("Document needs one input".into()));
    }
    let input = &req.inputs[0];
    let info = crate::inspect(input)?;
    let route = Registry::with_documents(manager).path(info.format, req.to)?;
    if route
        .iter()
        .any(|c| !matches!(c.engine_id, "text_pdf" | "libreoffice" | "pandoc"))
    {
        return Err(Error::Unsupported(
            "No available document conversion path".into(),
        ));
    }
    if fs::metadata(input)?.len() > 512 * 1024 * 1024 {
        return Err(Error::Limit("Document input 512 MiB".into()));
    }
    fs::create_dir_all(&req.output_dir)?;
    let work = crate::distribution::scratch_dir(&req.output_dir)?;
    let mut source = input.clone();
    for (index, edge) in route.iter().enumerate() {
        if cancel.load(std::sync::atomic::Ordering::Acquire) {
            return Err(Error::Cancelled);
        }
        let output = work
            .path()
            .join(format!("step-{index}.{}", edge.target.extension()));
        if edge.engine_id == "text_pdf" {
            text_pdf::write(&source, &output, cancel)?;
        } else {
            let mut spec = ProcessSpec::new(manager.require(if edge.engine_id == "pandoc" {
                EngineId::Pandoc
            } else {
                EngineId::Libreoffice
            })?);
            spec.timeout = Duration::from_secs(180);
            spec.watch = Some(OutputWatch {
                path: work.path().into(),
                max_bytes: 1024 * 1024 * 1024,
                max_files: 10000,
            });
            if edge.engine_id == "pandoc" {
                spec.args = pandoc_args(&source, edge.source, edge.target, &output)?;
                run_process(&spec, cancel, &|_| {})?;
            } else {
                let profile = work.path().join(format!("profile-{index}"));
                adapters::profile(&profile)?;
                let dir = work.path().join(format!("office-{index}"));
                fs::create_dir(&dir)?;
                spec.args = libreoffice_args(&source, edge.source, edge.target, &dir, &profile)?;
                run_process(&spec, cancel, &|_| {})?;
                let generated = dir.join(staging::output_name(&source, edge.target.extension())?);
                fs::rename(generated, &output)?;
            }
        }
        verify(&output, edge.target, cancel)?;
        source = output;
    }
    let stage = staging::FileStage::new(&req.output_dir)?;
    fs::copy(&source, stage.path())?;
    verify(stage.path(), req.to, cancel)?;
    let bytes = fs::metadata(stage.path())?.len();
    let (output, skipped) = stage.publish(
        &req.output_dir.join(req.output_name(req.to.extension())?),
        req.conflict,
        &req.inputs,
        cancel,
    )?;
    Ok(Conversion{output,input_bytes:info.bytes,output_bytes:bytes,skipped,lossless:false,message:"Output reopened and parsed. Layout fidelity is not guaranteed for document conversions; TXT→PDF embeds Noto Sans and verifies Unicode text.".into()})
}
pub fn convert_request(req: &Request, cancel: &AtomicBool) -> Result<Conversion> {
    convert_with_manager(
        req,
        &EngineManager::new(EngineManager::default_root()?),
        cancel,
    )
}

#[cfg(test)]
mod bounded_tests {
    #[test]
    fn l10_zip_payload_reads_are_bounded_independently_of_declared_size() {
        let mut out = Vec::new();
        assert!(matches!(
            crate::bounded::read(&b"oversized actual data"[..], &mut out, 4),
            Err(crate::Error::Limit(_))
        ));
        assert!(out.len() <= 5);
    }
}
