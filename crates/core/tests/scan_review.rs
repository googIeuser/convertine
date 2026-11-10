use convertine_core::*;
#[test]
fn scan_excludes_generated_outputs_and_shell_metadata_at_every_depth() {
    let d = tempfile::tempdir().unwrap();
    for file in [
        "keep.png",
        "sub/keep.csv",
        "sub/Convertine Output/old.png",
        "Convertine Output/old.csv",
        "Thumbs.db",
        "sub/desktop.ini",
        ".hidden.png",
    ] {
        let p = d.path().join(file);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, "data").unwrap();
    }
    let files = scan(d.path(), &d.path().join("out"), true).unwrap();
    assert_eq!(files.len(), 2, "{files:?}");
}
