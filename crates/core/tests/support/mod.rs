use std::sync::Mutex;
static SANDBOX: Mutex<Option<tempfile::TempDir>> = Mutex::new(None);
#[ctor::ctor]
fn isolate_test_process() {
    let directory = tempfile::Builder::new()
        .prefix("convertine-test-")
        .tempdir()
        .expect("test sandbox");
    let external = std::env::var_os("CONVERTINE_TEST_EXTERNAL_ENGINES").is_some();
    // Constructors run before the Rust test harness starts parallel threads.
    unsafe {
        if !external {
            std::env::set_var("CONVERTINE_ENGINES_DIR", directory.path().join("engines"));
        }
        std::env::set_var(
            "CONVERTINE_SETTINGS_DB",
            directory.path().join("settings.sqlite"),
        );
    }
    *SANDBOX.lock().expect("test sandbox lock") = Some(directory);
}
#[ctor::dtor]
fn remove_test_process_sandbox() {
    if let Ok(mut sandbox) = SANDBOX.lock() {
        drop(sandbox.take());
    }
}
