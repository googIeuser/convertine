mod support;
use convertine_core::*;
use std::{
    fs,
    io::{Cursor, Write},
    path::Path,
    sync::atomic::AtomicBool,
};
fn go(p: &Path, to: Format) -> Result<Conversion> {
    convert(
        &Request {
            inputs: vec![p.into()],
            to,
            output_dir: p.parent().unwrap().join("out"),
            options: Options::default(),
            conflict: Conflict::Rename,
        },
        &AtomicBool::new(false),
    )
}
#[test]
fn h1_relative_path_is_never_an_engine_directory() {
    let cwd = std::env::current_dir().unwrap();
    let d = tempfile::tempdir_in(&cwd).unwrap();
    fs::write(d.path().join("pandoc.exe"), b"planted").unwrap();
    fs::write(d.path().join("pdfium.dll"), b"planted").unwrap();
    let manager = external::EngineManager::new(d.path().join("managed"));
    let relative = d.path().strip_prefix(cwd).unwrap().to_path_buf();
    for id in [external::EngineId::Pandoc, external::EngineId::Pdfium] {
        assert!(
            manager
                .resolve_in(id, &[relative.clone(), "".into(), ".".into()])
                .unwrap()
                .is_none()
        );
    }
}
#[test]
fn m7_default_install_directories() {
    let d = tempfile::tempdir().unwrap();
    let dirs =
        external::installation_dirs(external::EngineId::Libreoffice, &[d.path().into()], None);
    assert!(dirs.contains(&d.path().join("LibreOffice/program")));
    let dirs = external::installation_dirs(external::EngineId::Pandoc, &[], Some(d.path()));
    assert!(dirs.contains(&d.path().join("Pandoc")));
}
#[test]
fn l11_operations_cancel_and_l14_rows_are_independent() {
    let hub = OperationRegistry::default();
    let op = hub.begin("inspect").unwrap();
    assert!(hub.cancel("inspect").unwrap());
    assert!(matches!(
        inspect_cancellable(Path::new("missing"), op.flag()),
        Err(Error::Cancelled)
    ));
    let manager = external::EngineManager::new(std::env::temp_dir().join("unused"));
    assert!(matches!(
        pdf::text_cancellable(&manager, Path::new("missing"), &[], op.flag()),
        Err(Error::Cancelled)
    ));
    let d = tempfile::tempdir().unwrap();
    let bad = d.path().join("bad.mp4");
    fs::write(&bad, b"\0\0\0\x18ftypmp42invalid").unwrap();
    let good = d.path().join("good.png");
    image::DynamicImage::new_rgb8(2, 2).save(&good).unwrap();
    let rows = [bad, good]
        .iter()
        .map(|p| inspect_row(p, &manager, &AtomicBool::new(false)))
        .collect::<Vec<_>>();
    assert!(rows[0].error.is_some());
    assert!(rows[1].info.is_some());
}
#[test]
fn l12_stderr_helper() {
    if std::env::var_os("CONVERTINE_REVIEW_HELPER").is_some() {
        eprintln!(r"\\?\C:\input {}", "x".repeat(10000));
        std::process::exit(1);
    }
}
#[test]
fn l12_error_only_retains_a_short_readable_tail() {
    let mut s = external::ProcessSpec::new(std::env::current_exe().unwrap());
    s.args = ["--exact", "l12_stderr_helper", "--nocapture"]
        .map(Into::into)
        .to_vec();
    s.env.push(("CONVERTINE_REVIEW_HELPER".into(), "1".into()));
    let e = external::run_process(&s, &AtomicBool::new(false), &|_| {})
        .unwrap_err()
        .to_string();
    assert!(e.len() < 5000);
    assert!(!e.contains(r"\\?\"));
}
#[test]
fn m2_gzip_all_members_are_extracted() {
    let d = tempfile::tempdir().unwrap();
    let input = d.path().join("multi.gz");
    let mut bytes = vec![];
    for part in [b"first".as_slice(), b"second"] {
        let mut w = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        w.write_all(part).unwrap();
        bytes.extend(w.finish().unwrap());
    }
    fs::write(&input, bytes).unwrap();
    let out = archive::extract(
        &input,
        &d.path().join("extract"),
        Conflict::Rename,
        &archive::ArchiveLimits::default(),
        &AtomicBool::new(false),
    )
    .unwrap();
    assert_eq!(fs::read(out.output.join("multi")).unwrap(), b"firstsecond");
}
#[test]
fn m3_own_twenty_mib_zero_archive_verifies() {
    let d = tempfile::tempdir().unwrap();
    let source = d.path().join("input");
    fs::create_dir(&source).unwrap();
    fs::write(source.join("zeros"), vec![0u8; 20 * 1024 * 1024]).unwrap();
    for format in [Format::Zip, Format::SevenZ, Format::Tgz] {
        let archive = archive::pack(
            &source,
            &d.path().join(format!("out.{}", format.extension())),
            format,
            &archive::ArchiveLimits::default(),
            &AtomicBool::new(false),
        )
        .unwrap();
        let out = archive::extract(
            &archive,
            &d.path().join(format!("unpack-{format:?}")),
            Conflict::Rename,
            &archive::ArchiveLimits::default(),
            &AtomicBool::new(false),
        )
        .unwrap();
        assert_eq!(
            fs::metadata(out.output.join("zeros")).unwrap().len(),
            20 * 1024 * 1024
        );
    }
}
#[test]
fn m4_plain_txt_commas_and_tabs_are_text() {
    let d = tempfile::tempdir().unwrap();
    for (i, text) in ["Merhaba, dünya.", "Merhaba\tdünya.", "a,b\n1,2\n3,4\n"]
        .iter()
        .enumerate()
    {
        let p = d.path().join(format!("{i}.txt"));
        fs::write(&p, text).unwrap();
        assert_eq!(inspect(&p).unwrap().format, Format::Txt);
        assert!(go(&p, Format::Pdf).is_ok());
    }
}
#[test]
fn l7_pretty_xml_ignores_indent_but_keeps_mixed_text() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("in.xml");
    fs::write(&p, "<root>\n  <child>value</child>\n</root>").unwrap();
    let out = go(&p, Format::Json).unwrap();
    let v: serde_json::Value = serde_json::from_slice(&fs::read(out.output).unwrap()).unwrap();
    assert!(v["root"].get("#text").is_none());
}
#[test]
fn l8_turkish_excel_csv_delimiter_and_encoding() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("excel.csv");
    fs::write(&p, b"ad;deger\r\n\xe7al\xfd\xfema;001\r\n").unwrap();
    let out = go(&p, Format::Json).unwrap();
    let v: serde_json::Value = serde_json::from_slice(&fs::read(out.output).unwrap()).unwrap();
    assert_eq!(v[0]["ad"], "çalışma");
    assert_eq!(v[0]["deger"], "001");
    assert!(out.message.contains("1254") && out.message.contains(';'));
}
#[test]
fn l9_no_false_lossless_claims() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("big.json");
    fs::write(&p, r#"{"n":184467440737095516160001}"#).unwrap();
    let yaml = go(&p, Format::Yaml);
    match yaml {
        Ok(v) => {
            let back = go(&v.output, Format::Json).unwrap();
            let s = fs::read_to_string(back.output).unwrap();
            assert!(s.contains("184467440737095516160001"));
            assert!(!v.lossless || !s.contains('"'));
        }
        Err(Error::Unsupported(_)) => {}
        Err(e) => panic!("{e}"),
    };
    let txt = d.path().join("text.txt");
    fs::write(&txt, "a\tb").unwrap();
    assert!(!go(&txt, Format::Pdf).unwrap().lossless);
}
#[test]
fn l13_extra_device_names_rejected() {
    for name in ["COM0", "LPT0.txt", "COM¹", "LPT².txt", "LPT³"] {
        assert!(archive::safe_path(name).is_err(), "{name}");
    }
}
#[test]
fn l15_utf16_is_not_mp3() {
    assert!(!media::looks_like_media(&[0xff, 0xfe, b'a', 0]));
    assert!(!media::looks_like_media(&[0xfe, 0xff, 0, b'a']));
}
#[test]
fn l3_l4_pax_paths_and_repeated_longlinks() {
    let d = tempfile::tempdir().unwrap();
    let input = d.path().join("in.tar");
    let mut w = tar::Builder::new(fs::File::create(&input).unwrap());
    w.append_pax_extensions([("path", "folder/ç.txt".as_bytes())])
        .unwrap();
    let mut h = tar::Header::new_gnu();
    h.set_size(2);
    h.set_mode(0o644);
    h.set_cksum();
    w.append_data(&mut h, "fallback", Cursor::new(b"ok"))
        .unwrap();
    for i in 0..2 {
        let mut h = tar::Header::new_gnu();
        h.set_entry_type(tar::EntryType::GNULongLink);
        h.set_size(2);
        h.set_mode(0o644);
        h.set_cksum();
        w.append_data(&mut h, "././@LongLink", Cursor::new(b"x\0"))
            .unwrap();
        let mut link = tar::Header::new_gnu();
        link.set_entry_type(tar::EntryType::Symlink);
        link.set_size(0);
        link.set_link_name("x").unwrap();
        link.set_mode(0o777);
        link.set_cksum();
        w.append_data(&mut link, format!("link{i}"), std::io::empty())
            .unwrap();
    }
    w.finish().unwrap();
    drop(w);
    let out = archive::extract(
        &input,
        &d.path().join("out"),
        Conflict::Rename,
        &archive::ArchiveLimits::default(),
        &AtomicBool::new(false),
    )
    .unwrap();
    assert_eq!(fs::read(out.output.join("folder/ç.txt")).unwrap(), b"ok");
    assert_eq!(out.warnings.len(), 2);
}
