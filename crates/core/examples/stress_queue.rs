use convertine_core::*;
use std::sync::atomic::AtomicBool;
fn main() -> Result<()> {
    let mut args = std::env::args_os().skip(1);
    let manifest = args
        .next()
        .ok_or_else(|| Error::Usage("manifest.json queue.db".into()))?;
    let db = args.next().ok_or_else(|| Error::Usage("queue.db".into()))?;
    let requests: Vec<Request> = serde_json::from_slice(&std::fs::read(manifest)?)
        .map_err(|e| Error::Input(e.to_string()))?;
    let queue = Queue::open(std::path::Path::new(&db))?;
    queue.enqueue_many(&requests)?;
    let start = std::time::Instant::now();
    queue.drain_with_cancel(2, &AtomicBool::new(false))?;
    let page = queue.page(QueueView::All, 0, 10)?;
    println!(
        "{}",
        serde_json::json!({"jobs": page.total, "counts":page.counts,"seconds":start.elapsed().as_secs_f64()})
    );
    if page.counts.get("done").copied().unwrap_or(0) != page.total {
        return Err(Error::Verification("Stress queue has failed jobs".into()));
    }
    Ok(())
}
