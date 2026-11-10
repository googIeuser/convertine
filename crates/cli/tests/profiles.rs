mod support;
use std::fs;
#[test]
fn imported_profile_converts_without_to_and_exports() {
    let d = tempfile::tempdir().unwrap();
    let db = d.path().join("settings.db");
    let input = d.path().join("source.png");
    image::DynamicImage::new_rgb8(3, 4).save(&input).unwrap();
    let json = d.path().join("profiles.json");
    fs::write(&json,r#"[{"name":"Test","filters":["png"],"to":"webp","options":{"lossless":true},"output_dir":null,"naming":"{stem}-web","conflict":"rename","builtin":false}]"#).unwrap();
    let run = || {
        let mut c = assert_cmd::cargo::cargo_bin_cmd!("convertine");
        c.env("CONVERTINE_SETTINGS_DB", &db);
        c
    };
    run()
        .args(["profiles", "import"])
        .arg(json)
        .assert()
        .success();
    let out = run()
        .arg("convert")
        .arg(&input)
        .args(["--profile", "Test", "--json"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let output = std::path::Path::new(v["output"].as_str().unwrap());
    assert_eq!(output.file_name().unwrap(), "source-web.webp");
    assert_eq!(image::open(output).unwrap().width(), 3);
    run().args(["profiles", "export"]).assert().success();
}

#[test]
fn profile_conflict_override_is_not_silently_ignored() {
    assert_cmd::cargo::cargo_bin_cmd!("convertine")
        .args([
            "convert",
            "x.png",
            "--profile",
            "Test",
            "--conflict",
            "skip",
        ])
        .assert()
        .code(2);
}
