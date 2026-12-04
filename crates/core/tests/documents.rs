mod support;
use convertine_core::*;
use std::{fs, sync::atomic::AtomicBool};
#[test]
fn turkish_text_pdf_embeds_font_and_extracts_exact_glyphs() {
    let d = tempfile::tempdir().unwrap();
    let text = "İstanbul, çalışma: ğüşöç ıİĞÜŞÖÇ.\nTürkçe metin ikinci satır.";
    let input = d.path().join("Türkçe.txt");
    fs::write(&input, text).unwrap();
    let result = convert(
        &Request {
            inputs: vec![input],
            to: Format::Pdf,
            output_dir: d.path().join("out"),
            options: Options::default(),
            conflict: Conflict::Rename,
        },
        &AtomicBool::new(false),
    )
    .unwrap();
    let pdf = lopdf::Document::load(result.output).unwrap();
    assert_eq!(pdf.get_pages().len(), 1);
    assert_eq!(
        pdf.extract_text(&[1])
            .unwrap()
            .split_whitespace()
            .collect::<String>(),
        text.split_whitespace().collect::<String>()
    );
    assert!(
        pdf.objects
            .values()
            .any(|v| v.as_dict().is_ok_and(|d| d.has(b"FontFile2")))
    );
}
#[test]
fn windows_1254_text_converts_to_pdf_with_exact_turkish_glyphs() {
    let d = tempfile::tempdir().unwrap();
    let text = "Iğdır'da çiçekçi Şükrü ışık açtı.\r\nİkinci satır: ÖĞÜŞÇ.";
    // Notepad "ANSI" on Turkish Windows: not valid UTF-8.
    let (bytes, _, unmappable) = encoding_rs::WINDOWS_1254.encode(text);
    assert!(!unmappable && std::str::from_utf8(&bytes).is_err());
    let input = d.path().join("ansi.txt");
    fs::write(&input, &bytes).unwrap();
    let result = convert(
        &Request {
            inputs: vec![input],
            to: Format::Pdf,
            output_dir: d.path().join("out"),
            options: Options::default(),
            conflict: Conflict::Rename,
        },
        &AtomicBool::new(false),
    )
    .unwrap();
    let pdf = lopdf::Document::load(result.output).unwrap();
    assert_eq!(
        pdf.extract_text(&[1])
            .unwrap()
            .split_whitespace()
            .collect::<String>(),
        text.split_whitespace().collect::<String>()
    );
}
#[test]
fn document_page_images_are_offered_through_pdf_when_pdfium_is_present() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path().join("engines");
    let manager = external::EngineManager::new(root.clone());
    if manager
        .resolve(external::EngineId::Pdfium)
        .unwrap()
        .is_none()
    {
        // No PDFium: page images are never offered.
        assert!(
            !Registry::with_documents(&manager)
                .targets(Format::Txt)
                .contains(&Format::Png)
        );
    }
    fs::create_dir_all(root.join("pdfium/bin")).unwrap();
    fs::write(root.join("pdfium/bin/pdfium.dll"), b"planted").unwrap();
    fs::create_dir_all(root.join("libreoffice/program")).unwrap();
    fs::write(root.join("libreoffice/program/soffice.exe"), b"planted").unwrap();
    let reg = Registry::with_documents(&manager);
    for source in [Format::Pptx, Format::Docx, Format::Xlsx, Format::Txt] {
        let targets = reg.targets(source);
        for to in [Format::Png, Format::Jpeg, Format::Tiff] {
            assert!(targets.contains(&to), "{source:?} → {to:?}");
            let route = reg.path(source, to).unwrap();
            assert_eq!(route.len(), 1);
            assert_eq!(route[0].output_shape, OutputShape::Directory);
        }
        // Page folders are never an intermediate step.
        assert!(!targets.contains(&Format::Webp), "{source:?} → WebP");
    }
    // Conversion reaches PDF with the document engine, then renders.
    assert!(
        reg.path(Format::Pptx, Format::Pdf)
            .unwrap()
            .iter()
            .all(|c| c.engine_id == "libreoffice")
    );
    // PDF sources keep their own PDFium capabilities; no duplicates are added.
    assert!(
        reg.capabilities
            .iter()
            .all(|c| c.engine_id != "document_pages" || c.source != Format::Pdf)
    );
}
#[test]
fn text_renders_to_verified_page_images_if_pdfium_installed() {
    let manager = external::EngineManager::new(external::EngineManager::default_root().unwrap());
    if manager
        .resolve(external::EngineId::Pdfium)
        .unwrap()
        .is_none()
    {
        eprintln!("SKIP document page images: pdfium.dll missing");
        return;
    }
    let d = tempfile::tempdir().unwrap();
    let input = d.path().join("slides.txt");
    fs::write(&input, "Türkçe sayfa ğüşöç İı\n".repeat(60)).unwrap();
    let mut options = Options::default();
    options.dpi = 72.;
    let out = convert(
        &Request {
            inputs: vec![input],
            to: Format::Png,
            output_dir: d.path().join("out"),
            options,
            conflict: Conflict::Rename,
        },
        &AtomicBool::new(false),
    )
    .unwrap();
    assert!(out.output.is_dir());
    assert!(out.output.ends_with("slides.png-pages"));
    let pages = fs::read_dir(&out.output).unwrap().count();
    assert_eq!(pages, 2, "60 lines at 47 per A4 page");
    let first = image::open(out.output.join("page-0001.png")).unwrap();
    assert_eq!((first.width(), first.height()), (595, 842));
}
#[test]
fn document_argv_isolated_profiles_and_literal_unicode_paths() {
    let d = tempfile::tempdir().unwrap();
    let input = d.path().join("-çalışma & words.docx");
    fs::write(&input, "fixture").unwrap();
    let profile = d.path().join("profile space");
    fs::create_dir(&profile).unwrap();
    let args =
        documents::libreoffice_args(&input, Format::Docx, Format::Pdf, d.path(), &profile).unwrap();
    let strings = args.iter().map(|s| s.to_string_lossy()).collect::<Vec<_>>();
    assert!(
        strings
            .iter()
            .any(|s| s.starts_with("-env:UserInstallation=file:///"))
    );
    assert!(strings.iter().any(|s| s == "--headless"));
    assert!(strings.last().unwrap().contains("-çalışma & words.docx"));
    assert!(std::path::Path::new(args.last().unwrap()).is_absolute());
    let pandoc = documents::pandoc_args(
        &input,
        Format::Docx,
        Format::Markdown,
        &d.path().join("out.md"),
    )
    .unwrap();
    assert!(pandoc.iter().any(|s| s == "--sandbox"));
    assert!(pandoc.iter().any(|s| s == "--"));
}
#[test]
fn review_m5_m8_profile_blocks_links_and_paths_are_normal() {
    let d = tempfile::tempdir().unwrap();
    let input = d.path().join("page.html");
    fs::write(&input, "<html></html>").unwrap();
    let profile = d.path().join("profile");
    documents::security_profile(&profile).unwrap();
    let config = fs::read_to_string(profile.join("user/registrymodifications.xcu")).unwrap();
    assert!(config.contains("BlockUntrustedRefererLinks"));
    assert!(config.contains("/org.openoffice.Office.Writer/Content/Update"));
    assert!(config.contains("/org.openoffice.Office.Calc/Content/Update"));
    assert!(config.contains("DisableOLEAutomation"));
    let args =
        documents::libreoffice_args(&input, Format::Html, Format::Pdf, d.path(), &profile).unwrap();
    assert!(args.iter().any(|a| a == "pdf:writer_web_pdf_Export"));
    assert!(!args.iter().any(|a| a.to_string_lossy().contains(r"\?\")));
}
#[test]
fn libreoffice_converts_into_deep_output_folders_if_installed() {
    let manager = external::EngineManager::new(external::EngineManager::default_root().unwrap());
    if manager
        .resolve(external::EngineId::Libreoffice)
        .unwrap()
        .is_none()
    {
        eprintln!("SKIP deep output folder: LibreOffice is not installed");
        return;
    }
    // The LibreOffice profile must not inherit the output folder's depth:
    // under a ~160-character folder its registry paths pass MAX_PATH.
    let d = tempfile::tempdir().unwrap();
    let output_dir = d.path().join("a".repeat(60)).join("b".repeat(60));
    let input = d.path().join("deep.txt");
    fs::write(&input, "Türkçe ğüşöç").unwrap();
    let out = documents::convert_with_manager(
        &Request {
            inputs: vec![input],
            to: Format::Odt,
            output_dir: output_dir.clone(),
            options: Options::default(),
            conflict: Conflict::Rename,
        },
        &manager,
        &AtomicBool::new(false),
    )
    .unwrap();
    assert!(out.output.starts_with(&output_dir) && out.output.is_file());
}
#[test]
fn external_document_adapters_if_installed() {
    let manager = external::EngineManager::new(external::EngineManager::default_root().unwrap());
    for id in [external::EngineId::Libreoffice, external::EngineId::Pandoc] {
        if manager.resolve(id).unwrap().is_none() {
            eprintln!(
                "SKIP {} integration: executable is not installed; only argv adapter tests ran",
                id.name()
            );
            continue;
        }
        let d = tempfile::tempdir().unwrap();
        let input = d.path().join("sample.txt");
        fs::write(&input, "Türkçe ğüşöç").unwrap();
        let (input, to) = if id == external::EngineId::Pandoc {
            let md = d.path().join("sample.md");
            fs::write(&md, "# Türkçe\n\nğüşöç").unwrap();
            (md, Format::Docx)
        } else {
            (input, Format::Odt)
        };
        documents::convert_with_manager(
            &Request {
                inputs: vec![input],
                to,
                output_dir: d.path().join("out"),
                options: Options::default(),
                conflict: Conflict::Rename,
            },
            &manager,
            &AtomicBool::new(false),
        )
        .unwrap();
    }
}
