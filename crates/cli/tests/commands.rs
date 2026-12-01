mod support;
use assert_cmd::Command;
#[test]
fn corrupt_partial_and_io_exits() {
    let d = tempfile::tempdir().unwrap();
    let input = d.path().join("in");
    std::fs::create_dir(&input).unwrap();
    let p = input.join("a.png");
    image::DynamicImage::new_rgb8(5, 7).save(&p).unwrap();
    let bad = input.join("bad.png");
    std::fs::write(&bad, b"\x89PNG\r\n\x1a\ninvalid").unwrap();
    let mut c = Command::new(assert_cmd::cargo::cargo_bin!("convertine"));
    c.arg("convert")
        .arg(&bad)
        .args(["--to", "jpg"])
        .assert()
        .code(4);
    let mut c = Command::new(assert_cmd::cargo::cargo_bin!("convertine"));
    c.arg("batch")
        .arg(&input)
        .args(["--to", "jpg", "--jobs", "2", "--json", "--output"])
        .arg(d.path().join("out"))
        .assert()
        .code(5);
    let occupied = d.path().join("occupied");
    std::fs::write(&occupied, b"file").unwrap();
    let mut c = Command::new(assert_cmd::cargo::cargo_bin!("convertine"));
    c.arg("convert")
        .arg(&p)
        .args(["--to", "jpg", "--output"])
        .arg(occupied)
        .assert()
        .code(6);
}
#[test]
fn exit_contract() {
    let mut c = Command::new(assert_cmd::cargo::cargo_bin!("convertine"));
    c.assert().code(2);
    let mut c = Command::new(assert_cmd::cargo::cargo_bin!("convertine"));
    c.args(["formats", "missing.png"]).assert().code(6);
    let mut c = Command::new(assert_cmd::cargo::cargo_bin!("convertine"));
    c.args(["formats", "--json"]).assert().success();
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("a.png");
    image::DynamicImage::new_rgb8(5, 7).save(&p).unwrap();
    let mut c = Command::new(assert_cmd::cargo::cargo_bin!("convertine"));
    c.arg("convert")
        .arg(&p)
        .args(["--to", "not-a-format"])
        .assert()
        .code(3);
    let mut c = Command::new(assert_cmd::cargo::cargo_bin!("convertine"));
    c.arg("convert")
        .arg(&p)
        .args(["--to", "webp", "--lossless", "--json", "--output"])
        .arg(d.path().join("out"))
        .assert()
        .success();
}
