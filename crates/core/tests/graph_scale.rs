mod support;
use convertine_core::*;
#[test]
fn unreachable_target_in_dense_media_graph_finishes_promptly() {
    let mut reg = Registry::default();
    let template = reg.capabilities[0].clone();
    reg.capabilities.clear();
    let formats = &Format::MEDIA[..12];
    for &from in formats {
        for &to in formats {
            if from != to {
                let mut c = template.clone();
                c.source = from;
                c.target = to;
                c.cost = 1;
                reg.capabilities.push(c);
            }
        }
    }
    let from = formats[0];
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(reg.path(from, Format::Png).is_err());
    });
    assert!(
        rx.recv_timeout(std::time::Duration::from_millis(500))
            .unwrap()
    );
}
