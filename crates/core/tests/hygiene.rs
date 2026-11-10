mod support;
use convertine_core::*;
#[test]
fn defaults_in_tests_are_isolated_from_user_settings() {
    let root = external::EngineManager::default_root().unwrap();
    assert!(
        root.starts_with(std::env::temp_dir()),
        "test engine root escaped TEMP: {root:?}"
    );
    let db = profiles::ProfileStore::default_path().unwrap();
    assert!(
        db.starts_with(std::env::temp_dir()),
        "test settings escaped TEMP: {db:?}"
    );
}
#[test]
fn desktop_unit_tests_do_not_use_native_registry() {
    let source = include_str!("../src/desktop.rs");
    let tests = source.split("#[cfg(test)]").last().unwrap();
    assert!(!tests.contains("HKEY_CURRENT_USER") && !tests.contains("RegKey::"));
}
