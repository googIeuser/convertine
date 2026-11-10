mod support;
use convertine_core::*;
use std::{fs, sync::atomic::AtomicBool};
#[test]
fn new_engines_skip_reports_existing_bytes_without_claiming_verification() {
    let d = tempfile::tempdir().unwrap();
    let json = d.path().join("in.json");
    fs::write(&json, r#"{"name":"value"}"#).unwrap();
    let text = d.path().join("note.txt");
    fs::write(&text, "Türkçe metin").unwrap();
    let cancel = AtomicBool::new(false);
    let native_pdf = convert(
        &Request {
            inputs: vec![text.clone()],
            to: Format::Pdf,
            output_dir: d.path().join("pdf"),
            options: Options::default(),
            conflict: Conflict::Rename,
        },
        &cancel,
    )
    .unwrap()
    .output;
    for (index, (source, to, options)) in [
        (json, Format::Yaml, Options::default()),
        (text, Format::Pdf, Options::default()),
        (
            native_pdf,
            Format::Pdf,
            Options {
                pdf: pdf::PdfOptions {
                    action: Some(pdf::Action::Merge),
                    ..Default::default()
                },
                ..Default::default()
            },
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let mut req = Request {
            inputs: vec![source],
            to,
            output_dir: d.path().join(format!("out-{index}")),
            options,
            conflict: Conflict::Rename,
        };
        let result = convert(&req, &cancel).unwrap();
        fs::write(&result.output, b"existing!").unwrap();
        req.conflict = Conflict::Skip;
        let skipped = convert(&req, &cancel).unwrap();
        assert!(skipped.skipped, "{to:?}");
        assert_eq!(skipped.output_bytes, 9, "{to:?}");
        assert!(!skipped.lossless);
    }
}
