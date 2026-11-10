mod support;
use convertine_core::desktop::*;
#[test]
fn hidden_windows_do_not_keep_an_invisible_process_alive() {
    assert_eq!(idle_decision(0, false, false), IdleDecision::Exit);
    assert_eq!(idle_decision(0, true, false), IdleDecision::Tray);
    assert_eq!(idle_decision(0, false, true), IdleDecision::Tray);
    assert_eq!(idle_decision(1, false, false), IdleDecision::Visible);
}
#[test]
fn forwarded_overflow_is_visible_not_silently_truncated() {
    let mut files = QuickFiles::default();
    files.push(
        (0..1001)
            .map(|i| format!(r"C:\files\{i}.png").into())
            .collect(),
    );
    assert_eq!(files.take().len(), 1000);
    assert!(files.error().is_some());
}
