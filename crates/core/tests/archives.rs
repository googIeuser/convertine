mod support;
use convertine_core::*;
use std::{
    fs,
    io::{Cursor, Write},
    sync::atomic::AtomicBool,
};
#[test]
fn archive_verification_directories_use_owned_partial_names() {
    use notify::Watcher;
    let d = tempfile::tempdir().unwrap();
    let input = d.path().join("input");
    fs::create_dir(&input).unwrap();
    fs::write(input.join("x.txt"), "content").unwrap();
    let out = d.path().join("out");
    fs::create_dir(&out).unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    let mut watcher = notify::recommended_watcher(move |e| {
        let _ = tx.send(e);
    })
    .unwrap();
    watcher
        .watch(&out, notify::RecursiveMode::NonRecursive)
        .unwrap();
    archive::pack(
        &input,
        &out.join("x.zip"),
        Format::Zip,
        &Default::default(),
        &AtomicBool::new(false),
    )
    .unwrap();
    std::thread::sleep(std::time::Duration::from_millis(100));
    let paths = rx
        .try_iter()
        .filter_map(|e: notify::Result<notify::Event>| e.ok())
        .flat_map(|e| e.paths)
        .collect::<Vec<_>>();
    assert!(!paths.is_empty());
    assert!(
        !paths
            .iter()
            .any(|p| p.file_name().unwrap().to_string_lossy().starts_with(".tmp")),
        "{paths:?}"
    );
    assert_eq!(
        fs::read_dir(&out).unwrap().count(),
        1,
        "successful verification left scratch artifacts"
    );
}
#[test]
fn archive_round_trips_all_formats_and_unicode() {
    let d = tempfile::tempdir().unwrap();
    let src = d.path().join("input");
    fs::create_dir(&src).unwrap();
    fs::create_dir(src.join("çalışma 文件")).unwrap();
    fs::write(src.join("çalışma 文件/data.txt"), b"content\n").unwrap();
    fs::write(src.join("empty"), b"").unwrap();
    let cancel = AtomicBool::new(false);
    for format in [
        Format::Zip,
        Format::SevenZ,
        Format::Tar,
        Format::Tgz,
        Format::Txz,
    ] {
        let output = archive::pack(
            &src,
            &d.path().join(format!("out.{}", format.extension())),
            format,
            &archive::ArchiveLimits::default(),
            &cancel,
        )
        .unwrap();
        let dest = d.path().join(format!("extract-{}", format.extension()));
        let result = archive::extract(
            &output,
            &dest,
            Conflict::Rename,
            &archive::ArchiveLimits::default(),
            &cancel,
        )
        .unwrap();
        assert_eq!(
            fs::read(result.output.join("çalışma 文件/data.txt")).unwrap(),
            b"content\n"
        );
        assert!(result.output.join("empty").is_file());
    }
    let single = src.join("empty");
    let gz = archive::pack(
        &single,
        &d.path().join("one.gz"),
        Format::Gz,
        &archive::ArchiveLimits::default(),
        &cancel,
    )
    .unwrap();
    let out = archive::extract(
        &gz,
        &d.path().join("gzip"),
        Conflict::Rename,
        &archive::ArchiveLimits::default(),
        &cancel,
    )
    .unwrap();
    assert_eq!(fs::read_dir(out.output).unwrap().count(), 1);
}
fn zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, bytes) in entries {
        w.start_file(
            *name,
            zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated),
        )
        .unwrap();
        w.write_all(bytes).unwrap();
    }
    w.finish().unwrap().into_inner()
}
#[test]
fn archive_attack_paths_bombs_duplicates_and_cancel() {
    let d = tempfile::tempdir().unwrap();
    let source = d.path().join("bad.zip");
    let cancel = AtomicBool::new(false);
    for name in [
        "../escape",
        "/absolute",
        "C:/drive",
        "\\\\host\\share",
        "CON.txt",
        "aux/x",
        "file:ads",
        "dir/../out",
        "name. ",
        "LPT1",
        "COM¹.txt",
    ] {
        fs::write(&source, zip(&[(name, b"x")])).unwrap();
        assert!(
            archive::extract(
                &source,
                &d.path().join("out"),
                Conflict::Rename,
                &archive::ArchiveLimits::default(),
                &cancel
            )
            .is_err(),
            "{name}"
        );
        assert!(!d.path().join("out").exists());
    }
    fs::write(&source, zip(&[("a", b"x"), ("A", b"y")])).unwrap();
    assert!(
        archive::extract(
            &source,
            &d.path().join("out"),
            Conflict::Rename,
            &archive::ArchiveLimits::default(),
            &cancel
        )
        .is_err()
    );
    let large = vec![0u8; 200_000];
    fs::write(&source, zip(&[("large", &large)])).unwrap();
    for limits in [
        archive::ArchiveLimits {
            max_total: 100,
            ..Default::default()
        },
        archive::ArchiveLimits {
            max_entry: 100,
            ..Default::default()
        },
        archive::ArchiveLimits {
            max_ratio: 2,
            ..Default::default()
        },
        archive::ArchiveLimits {
            max_entries: 0,
            ..Default::default()
        },
    ] {
        assert!(
            archive::extract(
                &source,
                &d.path().join("out"),
                Conflict::Rename,
                &limits,
                &cancel
            )
            .is_err()
        );
    }
    assert!(matches!(
        archive::extract(
            &source,
            &d.path().join("out"),
            Conflict::Rename,
            &archive::ArchiveLimits::default(),
            &AtomicBool::new(true)
        ),
        Err(Error::Cancelled)
    ));
    assert_eq!(fs::read_dir(d.path()).unwrap().count(), 1);
}
#[test]
fn archive_links_are_skipped_with_warning() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("link.tar");
    let mut builder = tar::Builder::new(fs::File::create(&path).unwrap());
    for kind in [tar::EntryType::Symlink, tar::EntryType::Link] {
        let mut h = tar::Header::new_gnu();
        h.set_entry_type(kind);
        h.set_size(0);
        h.set_mode(0o777);
        h.set_link_name("../outside").unwrap();
        h.set_cksum();
        builder
            .append_data(&mut h, format!("link-{}", kind.as_byte()), Cursor::new([]))
            .unwrap();
    }
    builder.finish().unwrap();
    drop(builder);
    let result = archive::extract(
        &path,
        &d.path().join("out"),
        Conflict::Rename,
        &archive::ArchiveLimits::default(),
        &AtomicBool::new(false),
    )
    .unwrap();
    assert_eq!(result.warnings.len(), 2);
    assert_eq!(fs::read_dir(result.output).unwrap().count(), 0);
}
#[test]
fn archive_to_archive_repack_gzip_is_content_not_a_wrapped_zip() {
    let d = tempfile::tempdir().unwrap();
    let input = d.path().join("single.zip");
    fs::write(&input, zip(&[("one.txt", b"actual file content")])).unwrap();
    let req = Request {
        inputs: vec![input.clone()],
        to: Format::Gz,
        output_dir: d.path().join("out"),
        options: Options::default(),
        conflict: Conflict::Rename,
    };
    let result = convert(&req, &AtomicBool::new(false)).unwrap();
    let extracted = archive::extract(
        &result.output,
        &d.path().join("unpacked"),
        Conflict::Rename,
        &archive::ArchiveLimits::default(),
        &AtomicBool::new(false),
    )
    .unwrap();
    assert_eq!(
        fs::read(extracted.output.join("one.txt")).unwrap(),
        b"actual file content"
    );
    let mut req = req;
    req.to = Format::SevenZ;
    let result = convert(&req, &AtomicBool::new(false)).unwrap();
    let extracted = archive::extract(
        &result.output,
        &d.path().join("seven"),
        Conflict::Rename,
        &archive::ArchiveLimits::default(),
        &AtomicBool::new(false),
    )
    .unwrap();
    assert_eq!(
        fs::read(extracted.output.join("one.txt")).unwrap(),
        b"actual file content"
    );
}

#[test]
fn cancelled_archive_read_has_cancelled_error() {
    let d = tempfile::tempdir().unwrap();
    let folder = d.path().join("input");
    std::fs::create_dir(&folder).unwrap();
    std::fs::write(folder.join("large.bin"), vec![17; 64 * 1024 * 1024]).unwrap();
    let cancel = std::sync::atomic::AtomicBool::new(false);
    std::thread::scope(|scope| {
        scope.spawn(|| {
            std::thread::sleep(std::time::Duration::from_millis(30));
            cancel.store(true, std::sync::atomic::Ordering::Release);
        });
        let r = convert(
            &Request {
                inputs: vec![folder],
                to: Format::Zip,
                output_dir: d.path().join("out"),
                options: Options::default(),
                conflict: Conflict::Rename,
            },
            &cancel,
        );
        assert!(matches!(r, Err(Error::Cancelled)), "{r:?}");
    });
}

#[test]
fn gzip_extraction_preserves_header_name_or_archive_stem() {
    let d = tempfile::tempdir().unwrap();
    for named in [false, true] {
        let p = d
            .path()
            .join(if named { "named.gz" } else { "report.csv.gz" });
        let builder = if named {
            flate2::GzBuilder::new().filename("original.csv")
        } else {
            flate2::GzBuilder::new()
        };
        let mut w = builder.write(
            fs::File::create(&p).unwrap(),
            flate2::Compression::default(),
        );
        w.write_all(b"a,b\n1,2\n").unwrap();
        w.finish().unwrap();
        let out = archive::extract(
            &p,
            &d.path().join(if named { "named" } else { "stem" }),
            Conflict::Rename,
            &archive::ArchiveLimits::default(),
            &AtomicBool::new(false),
        )
        .unwrap();
        assert!(
            out.output
                .join(if named { "original.csv" } else { "report.csv" })
                .is_file()
        );
    }
}
#[test]
fn gzip_header_names_decode_latin1_and_fall_back_when_unsafe() {
    let d = tempfile::tempdir().unwrap();
    // RFC 1952 FNAME is ISO 8859-1: "çiçek.txt" is stored as E7 69 E7 65 6B.
    for (index, (stored, expected)) in [
        (&b"\xe7i\xe7ek.txt"[..], "çiçek.txt"),
        ("çiçek.txt".as_bytes(), "çiçek.txt"),
        (&b"../../evil.txt"[..], "evil.txt"),
        (&b"CON"[..], "fallback"),
        (&b"a:b.txt"[..], "fallback"),
    ]
    .into_iter()
    .enumerate()
    {
        let p = d.path().join(format!("case{index}")).join("fallback.gz");
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        let mut w = flate2::GzBuilder::new().filename(stored).write(
            fs::File::create(&p).unwrap(),
            flate2::Compression::default(),
        );
        w.write_all(b"hello\n").unwrap();
        w.finish().unwrap();
        let out = archive::extract(
            &p,
            &p.parent().unwrap().join("out"),
            Conflict::Rename,
            &archive::ArchiveLimits::default(),
            &AtomicBool::new(false),
        )
        .unwrap_or_else(|e| panic!("{stored:?}: {e}"));
        assert_eq!(
            fs::read(out.output.join(expected)).unwrap(),
            b"hello\n",
            "{stored:?}"
        );
    }
}
#[test]
fn zip_based_office_document_to_gzip_is_a_single_file() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("doc.docx");
    let mut w = zip::ZipWriter::new(fs::File::create(&p).unwrap());
    for name in ["[Content_Types].xml", "word/document.xml"] {
        w.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        w.write_all(b"<doc/>").unwrap();
    }
    w.finish().unwrap();
    let out = convert(
        &Request {
            inputs: vec![p.clone()],
            to: Format::Gz,
            output_dir: d.path().join("out"),
            options: Options::default(),
            conflict: Conflict::Rename,
        },
        &AtomicBool::new(false),
    )
    .unwrap();
    let mut bytes = Vec::new();
    std::io::Read::read_to_end(
        &mut flate2::read::GzDecoder::new(fs::File::open(out.output).unwrap()),
        &mut bytes,
    )
    .unwrap();
    assert_eq!(bytes, fs::read(p).unwrap());
}
