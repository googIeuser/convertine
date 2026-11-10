mod support;
use convertine_core::*;
use std::{fs, path::Path, sync::atomic::AtomicBool};
#[test]
fn actual_office_routes() {
    if std::env::var_os("CONVERTINE_TEST_OFFICE").is_none() {
        eprintln!("SKIP actual Office matrix: run scripts/test_office.py for official TEMP tools");
        return;
    }
    let manager = external::EngineManager::new(external::EngineManager::default_root().unwrap());
    let d = tempfile::tempdir().unwrap();
    let md = d.path().join("Türkçe.md");
    fs::write(&md, "# Türkçe belge\n\nçalışma ğüşöç İı\n").unwrap();
    let run = |p: &Path, to| {
        let r = documents::convert_with_manager(
            &Request {
                inputs: vec![p.into()],
                to,
                output_dir: d.path().join(format!("{to:?}")),
                options: Options::default(),
                conflict: Conflict::Rename,
            },
            &manager,
            &AtomicBool::new(false),
        )
        .unwrap();
        println!(
            "REAL {:?} → {:?}: {} bytes",
            p.extension(),
            to,
            r.output_bytes
        );
        r.output
    };
    let docx = run(&md, Format::Docx);
    let pdf = run(&docx, Format::Pdf);
    let doc = lopdf::Document::load(pdf).unwrap();
    assert!(doc.extract_text(&[1]).unwrap().contains("Türkçe"));
    let odt = run(&docx, Format::Odt);
    run(&odt, Format::Docx);
    use std::io::{Read, Write};
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let address = listener.local_addr().unwrap();
    let hits = Arc::new(AtomicUsize::new(0));
    let stop = Arc::new(AtomicBool::new(false));
    let (counter, done) = (hits.clone(), stop.clone());
    let server = std::thread::spawn(move || {
        while !done.load(Ordering::Relaxed) {
            if let Ok((mut socket, _)) = listener.accept() {
                counter.fetch_add(1, Ordering::Relaxed);
                let mut buf = [0; 1024];
                let _ = socket.read(&mut buf);
                let _ = socket.write_all(
                    b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                );
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    });
    let html = d.path().join("page.html");
    fs::write(
        &html,
        format!("<!doctype html><html><meta charset='utf-8'><body>Türkçe ğüşöç<img src='http://{address}/beacon.png'></body></html>"),
    )
    .unwrap();
    run(&html, Format::Pdf);
    stop.store(true, Ordering::Relaxed);
    server.join().unwrap();
    assert_eq!(
        hits.load(Ordering::Relaxed),
        0,
        "LibreOffice fetched remote graphics"
    );
    let back = run(&docx, Format::Markdown);
    assert!(fs::read_to_string(back).unwrap().contains("çalışma"));
}
