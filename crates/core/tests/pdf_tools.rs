mod support;
use convertine_core::*;
use std::{path::Path, sync::atomic::AtomicBool};
fn image_pdf(dir: &Path, name: &str, w: u32) -> std::path::PathBuf {
    let png = dir.join(format!("{name}.png"));
    image::DynamicImage::new_rgb8(w, 20).save(&png).unwrap();
    convert(
        &Request {
            inputs: vec![png],
            to: Format::Pdf,
            output_dir: dir.into(),
            options: Options::default(),
            conflict: Conflict::Rename,
        },
        &AtomicBool::new(false),
    )
    .unwrap()
    .output
}
#[test]
fn pdf_merge_select_reorder_rotate_split_reopen() {
    let d = tempfile::tempdir().unwrap();
    let a = image_pdf(d.path(), "a", 40);
    let b = image_pdf(d.path(), "b", 80);
    let merged = d.path().join("merged.pdf");
    let cancel = AtomicBool::new(false);
    pdf::run(
        &pdf::PdfRequest {
            inputs: vec![a, b],
            output: merged.clone(),
            action: pdf::Action::Merge,
            pages: vec![],
            degrees: 0,
            conflict: Conflict::Rename,
        },
        &cancel,
    )
    .unwrap();
    assert_eq!(lopdf::Document::load(&merged).unwrap().get_pages().len(), 2);
    let select = d.path().join("select.pdf");
    pdf::run(
        &pdf::PdfRequest {
            inputs: vec![merged.clone()],
            output: select.clone(),
            action: pdf::Action::Select,
            pages: vec![2, 1, 2],
            degrees: 0,
            conflict: Conflict::Rename,
        },
        &cancel,
    )
    .unwrap();
    let doc = lopdf::Document::load(&select).unwrap();
    let widths = doc
        .get_pages()
        .values()
        .map(|id| {
            doc.get_dictionary(*id)
                .unwrap()
                .get(b"MediaBox")
                .unwrap()
                .as_array()
                .unwrap()[2]
                .as_float()
                .unwrap()
        })
        .collect::<Vec<_>>();
    assert_eq!(widths, vec![60., 30., 60.]);
    let rotate = d.path().join("rotate.pdf");
    pdf::run(
        &pdf::PdfRequest {
            inputs: vec![select],
            output: rotate.clone(),
            action: pdf::Action::Rotate,
            pages: vec![2],
            degrees: 90,
            conflict: Conflict::Rename,
        },
        &cancel,
    )
    .unwrap();
    let doc = lopdf::Document::load(&rotate).unwrap();
    assert_eq!(
        doc.get_dictionary(*doc.get_pages().get(&2).unwrap())
            .unwrap()
            .get(b"Rotate")
            .unwrap()
            .as_i64()
            .unwrap(),
        90
    );
    let split = d.path().join("split");
    pdf::run(
        &pdf::PdfRequest {
            inputs: vec![rotate],
            output: split.clone(),
            action: pdf::Action::Split,
            pages: vec![],
            degrees: 0,
            conflict: Conflict::Rename,
        },
        &cancel,
    )
    .unwrap();
    let files = std::fs::read_dir(split)
        .unwrap()
        .collect::<std::result::Result<Vec<_>, _>>()
        .unwrap();
    assert_eq!(files.len(), 3);
    for f in files {
        assert_eq!(
            lopdf::Document::load(f.path()).unwrap().get_pages().len(),
            1
        );
    }
    assert_eq!(pdf::parse_pages("3,1-2,1").unwrap(), vec![3, 1, 2, 1]);
    assert!(pdf::parse_pages("0,2").is_err());
}
#[test]
fn image_tiff_round_trip_pixels() {
    let d = tempfile::tempdir().unwrap();
    let png = d.path().join("rgba.png");
    let source = image::RgbaImage::from_fn(19, 13, |x, y| {
        image::Rgba([x as u8, y as u8, 123, (x * 7) as u8])
    });
    source.save(&png).unwrap();
    let out = convert(
        &Request {
            inputs: vec![png],
            to: Format::Tiff,
            output_dir: d.path().into(),
            options: Options::default(),
            conflict: Conflict::Rename,
        },
        &AtomicBool::new(false),
    )
    .unwrap();
    assert_eq!(inspect(&out.output).unwrap().format, Format::Tiff);
    assert_eq!(image::open(out.output).unwrap().to_rgba8(), source);
}
#[test]
fn pdfium_render_and_text_if_installed() {
    let manager = external::EngineManager::new(external::EngineManager::default_root().unwrap());
    if manager
        .resolve(external::EngineId::Pdfium)
        .unwrap()
        .is_none()
    {
        eprintln!(
            "SKIP PDFium render integration: pdfium.dll missing (run scripts/test_pdfium.py for a TEMP install)"
        );
        return;
    }
    let d = tempfile::tempdir().unwrap();
    let input = image_pdf(d.path(), "render", 40);
    let output = d.path().join("rendered");
    let paths = pdf::render(
        &manager,
        &input,
        &output,
        Format::Png,
        &[1],
        144.,
        &AtomicBool::new(false),
    )
    .unwrap();
    assert_eq!(paths.len(), 1);
    let im = image::open(&paths[0]).unwrap();
    assert_eq!((im.width(), im.height()), (60, 30));
    assert!(pdf::text(&manager, &input, &[1]).unwrap().is_empty());
    for to in [Format::Jpeg, Format::Tiff] {
        let paths = pdf::render(
            &manager,
            &input,
            &d.path().join(to.extension()),
            to,
            &[1],
            144.,
            &AtomicBool::new(false),
        )
        .unwrap();
        let im = image::open(&paths[0]).unwrap();
        assert_eq!((im.width(), im.height()), (60, 30));
    }
    let text = d.path().join("text.txt");
    std::fs::write(&text, "Türkçe ğüşöç İı").unwrap();
    let pdf = convert(
        &Request {
            inputs: vec![text],
            to: Format::Pdf,
            output_dir: d.path().into(),
            options: Options::default(),
            conflict: Conflict::Rename,
        },
        &AtomicBool::new(false),
    )
    .unwrap();
    assert!(
        pdf::text(&manager, &pdf.output, &[1])
            .unwrap()
            .contains("Türkçe ğüşöç İı")
    );
}

#[test]
fn selected_pdf_cannot_reach_unselected_page_tree() {
    use lopdf::{Document, Object, Stream, dictionary};
    let d = tempfile::tempdir().unwrap();
    let input = d.path().join("linked.pdf");
    let mut doc = Document::with_version("1.7");
    let root = doc.new_object_id();
    let pages: Vec<_> = (0..3).map(|_| doc.new_object_id()).collect();
    for (i, id) in pages.iter().enumerate() {
        let contents = doc.add_object(Stream::new(
            dictionary! {},
            format!("SECRET_PAGE_{i}").into_bytes(),
        ));
        let annotation = doc.add_object(dictionary! {"Type"=>"Annot", "Subtype"=>"Link", "P"=>*id, "Dest"=>vec![Object::Reference(pages[(i+1)%3]), Object::Name(b"Fit".to_vec())]});
        doc.objects.insert(*id, dictionary! {"Type"=>"Page", "Parent"=>root,"MediaBox"=>vec![0.into(),0.into(),100.into(),100.into()],"Contents"=>contents,"Annots"=>vec![Object::Reference(annotation)]}.into());
    }
    doc.objects.insert(root, dictionary! {"Type"=>"Pages","Kids"=>pages.iter().map(|id| Object::Reference(*id)).collect::<Vec<_>>(),"Count"=>3}.into());
    let catalog = doc.add_object(dictionary! {"Type"=>"Catalog","Pages"=>root});
    doc.trailer.set("Root", catalog);
    doc.save(&input).unwrap();
    for action in [
        pdf::Action::Select,
        pdf::Action::Merge,
        pdf::Action::Split,
        pdf::Action::Rotate,
    ] {
        let out = d.path().join(format!("{action:?}.pdf"));
        let outputs = pdf::run(
            &pdf::PdfRequest {
                inputs: vec![input.clone()],
                output: out,
                action,
                pages: vec![1],
                degrees: 90,
                conflict: Conflict::Rename,
            },
            &AtomicBool::new(false),
        )
        .unwrap();
        let result = Document::load(&outputs[0]).unwrap();
        let page_objects = result
            .objects
            .values()
            .filter(|o| {
                o.as_dict().is_ok_and(|d| {
                    d.get(b"Type")
                        .is_ok_and(|t| t.as_name().is_ok_and(|n| n == b"Page"))
                })
            })
            .count();
        assert_eq!(
            page_objects,
            if action == pdf::Action::Rotate { 3 } else { 1 },
            "{action:?} retained an old page tree"
        );
        if action != pdf::Action::Rotate {
            for o in result.objects.values() {
                if let Ok(stream) = o.as_stream() {
                    let bytes = stream
                        .decompressed_content()
                        .unwrap_or_else(|_| stream.content.clone());
                    assert!(
                        !String::from_utf8_lossy(&bytes).contains("SECRET_PAGE_1"),
                        "{action:?}"
                    );
                    assert!(
                        !String::from_utf8_lossy(&bytes).contains("SECRET_PAGE_2"),
                        "{action:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn split_reports_each_page_and_honors_profile_stem() {
    let d = tempfile::tempdir().unwrap();
    let a = image_pdf(d.path(), "first", 20);
    let b = image_pdf(d.path(), "second", 30);
    let merged = d.path().join("source.pdf");
    pdf::run(
        &pdf::PdfRequest {
            inputs: vec![a, b],
            output: merged.clone(),
            action: pdf::Action::Merge,
            pages: vec![],
            degrees: 0,
            conflict: Conflict::Rename,
        },
        &AtomicBool::new(false),
    )
    .unwrap();
    let ticks = std::sync::Mutex::new(Vec::new());
    let r = convert_with_progress(
        &Request {
            inputs: vec![merged],
            to: Format::Pdf,
            output_dir: d.path().join("out"),
            options: Options {
                output_stem: Some("custom-name".into()),
                pdf: pdf::PdfOptions {
                    action: Some(pdf::Action::Split),
                    ..Default::default()
                },
                ..Default::default()
            },
            conflict: Conflict::Rename,
        },
        &AtomicBool::new(false),
        system_thread_budget(),
        1,
        &|p| ticks.lock().unwrap().push(p),
    )
    .unwrap();
    assert!(
        ticks.lock().unwrap().len() >= 2,
        "missing per-page progress"
    );
    assert_eq!(r.output.file_name().unwrap(), "custom-name");
}
