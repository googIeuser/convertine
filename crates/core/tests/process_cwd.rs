mod support;
use convertine_core::external::*;
use std::sync::atomic::AtomicBool;
#[test]
fn helper_cwd() {
    if std::env::var_os("CONVERTINE_CWD_HELPER").is_some() {
        assert_eq!(
            std::fs::canonicalize(std::env::current_dir().unwrap()).unwrap(),
            std::fs::canonicalize(std::env::current_exe().unwrap().parent().unwrap()).unwrap()
        );
    }
}
#[test]
fn engine_process_uses_its_own_working_directory() {
    let mut p = ProcessSpec::new(std::env::current_exe().unwrap());
    p.args = ["--exact", "helper_cwd"].map(Into::into).to_vec();
    p.env.push(("CONVERTINE_CWD_HELPER".into(), "1".into()));
    run_process(&p, &AtomicBool::new(false), &|_| {}).unwrap();
}
