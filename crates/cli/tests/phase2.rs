mod support;
use assert_cmd::Command;
fn cli() -> Command {
    Command::new(assert_cmd::cargo::cargo_bin!("convertine"))
}
#[test]
fn pdf_subcommands_and_data_archive_commands_reopen_outputs() {
    let d = tempfile::tempdir().unwrap();
    let text = d.path().join("a.txt");
    std::fs::write(&text, "Türkçe ğüşöç").unwrap();
    let out = d.path().join("out");
    cli()
        .arg("convert")
        .arg(&text)
        .args(["--to", "pdf", "--output"])
        .arg(&out)
        .assert()
        .success();
    let source = out.join("a.pdf");
    let merged = d.path().join("merged.pdf");
    cli()
        .args(["pdf", "merge"])
        .arg(&source)
        .arg(&source)
        .arg("-o")
        .arg(&merged)
        .assert()
        .success();
    assert_eq!(lopdf::Document::load(&merged).unwrap().get_pages().len(), 2);
    let rotated = d.path().join("rotated.pdf");
    cli()
        .args(["pdf", "rotate"])
        .arg(&merged)
        .args(["--pages", "2", "--degrees", "90", "-o"])
        .arg(&rotated)
        .assert()
        .success();
    assert_eq!(lopdf::Document::load(rotated).unwrap().get_pages().len(), 2);
    let csv = d.path().join("a.csv");
    std::fs::write(&csv, "name,value\nç,001\n").unwrap();
    cli()
        .arg("convert")
        .arg(csv)
        .args(["--to", "xlsx", "--output"])
        .arg(&out)
        .assert()
        .success();
    let folder = d.path().join("folder");
    std::fs::create_dir(&folder).unwrap();
    std::fs::write(folder.join("ç.txt"), "bytes").unwrap();
    cli()
        .arg("convert")
        .arg(folder)
        .args(["--to", "7z", "--output"])
        .arg(&out)
        .assert()
        .success();
    let extract = d.path().join("extract");
    cli()
        .arg("extract")
        .arg(out.join("folder.7z"))
        .arg("--output")
        .arg(&extract)
        .assert()
        .success();
    assert_eq!(std::fs::read(extract.join("ç.txt")).unwrap(), b"bytes");
}
