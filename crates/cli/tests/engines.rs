mod support;
#[test]
fn engine_info_does_not_install_and_requires_license_acknowledgement() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path().join("engines");
    let mut command = assert_cmd::cargo::cargo_bin_cmd!("convertine");
    let out = command
        .env("CONVERTINE_ENGINES_DIR", &root)
        .args(["engines", "info", "ffmpeg", "--json"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let info: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(info["version"], "9.0.2");
    assert_eq!(info["sha256"].as_str().unwrap().len(), 64);
    assert!(!root.exists());
    let mut command = assert_cmd::cargo::cargo_bin_cmd!("convertine");
    command
        .env("CONVERTINE_ENGINES_DIR", &root)
        .args(["engines", "install", "ffmpeg"])
        .assert()
        .code(2);
    assert!(!root.exists());
}
