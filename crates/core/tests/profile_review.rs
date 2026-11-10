mod support;
use convertine_core::*;
fn profile(name: &str) -> profiles::Profile {
    let mut p = profiles::builtins().pop().unwrap();
    p.name = name.into();
    p.builtin = false;
    p
}
#[test]
fn import_never_silently_replaces_a_profile() {
    let d = tempfile::tempdir().unwrap();
    let store = profiles::ProfileStore::open(&d.path().join("db")).unwrap();
    let p = profile("Existing");
    store.save(&p).unwrap();
    let mut other = p.clone();
    other.to = Format::Png;
    assert!(
        store
            .import(&serde_json::to_string(&vec![other]).unwrap())
            .is_err()
    );
    assert_eq!(store.get("Existing").unwrap().to, p.to);
}
#[test]
fn risky_import_requires_explicit_acknowledgement() {
    let d = tempfile::tempdir().unwrap();
    let store = profiles::ProfileStore::open(&d.path().join("db")).unwrap();
    let mut p = profile("UNC");
    p.output_dir = Some(r"\\host\share".into());
    p.conflict = Conflict::Overwrite;
    assert!(
        store
            .import(&serde_json::to_string(&vec![p]).unwrap())
            .is_err()
    );
}
#[test]
fn import_limit_failure_is_atomic() {
    let d = tempfile::tempdir().unwrap();
    let store = profiles::ProfileStore::open(&d.path().join("db")).unwrap();
    for i in 0..999 {
        store.save(&profile(&format!("p{i}"))).unwrap();
    }
    assert!(
        store
            .import(&serde_json::to_string(&vec![profile("new1"), profile("new2")]).unwrap())
            .is_err()
    );
    assert!(store.get("new1").is_err());
}
#[test]
fn profile_stems_are_sanitized_without_breaking_unicode() {
    let d = tempfile::tempdir().unwrap();
    for name in ["photo .png".into(), format!("{}.png", "文".repeat(90))] {
        let f = d.path().join(name);
        image::DynamicImage::new_rgb8(2, 2).save(&f).unwrap();
        let p = profile("Photo");
        let req = p.request(&f).unwrap();
        let stem = req.options.output_stem.unwrap();
        assert!(stem.len() <= 240);
        assert!(!stem.ends_with([' ', '.']));
    }
}
