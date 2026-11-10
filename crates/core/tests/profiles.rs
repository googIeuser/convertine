mod support;
use convertine_core::*;
use std::fs;
#[test]
fn profiles_persist_export_filter_and_name_safely() {
    let d = tempfile::tempdir().unwrap();
    let db = d.path().join("settings.sqlite");
    let store = profiles::ProfileStore::open(&db).unwrap();
    let mut p = profiles::builtins().remove(0);
    p.name = "Arşivim".into();
    p.builtin = false;
    p.naming = "{stem}-archive".into();
    store.save(&p).unwrap();
    drop(store);
    let store = profiles::ProfileStore::open(&db).unwrap();
    let p = store.get("Arşivim").unwrap();
    let image = d.path().join("çalışma.png");
    image::DynamicImage::new_rgb8(4, 3).save(&image).unwrap();
    assert!(p.request(&image).is_err());
    let mut p = p;
    p.filters = vec![Format::Png];
    p.to = Format::Webp;
    p.options.lossless = true;
    let req = p.request(&image).unwrap();
    let out = convert(&req, &std::sync::atomic::AtomicBool::new(false)).unwrap();
    assert_eq!(out.output.file_name().unwrap(), "çalışma-archive.webp");
    let json = store.export().unwrap();
    let other = profiles::ProfileStore::open(&d.path().join("other.db")).unwrap();
    other.import(&json).unwrap();
    assert_eq!(other.get("Arşivim").unwrap().naming, p.naming);
    p.naming = "../{stem}".into();
    assert!(store.save(&p).is_err());
    fs::write(d.path().join("import.json"), json).unwrap();
}
#[test]
fn recommendations_only_offer_registry_paths() {
    let r = Registry::default();
    let rows = profiles::recommendations(&r, Format::Png);
    assert!(rows.iter().any(|v| v.target == Format::Webp));
    assert!(rows.iter().all(|v| r.path(Format::Png, v.target).is_ok()));
    assert!(rows.iter().all(|v| v.target != Format::Mp4));
}
