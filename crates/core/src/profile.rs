/// Opt-in stage timing for reproducible CLI performance investigations.
pub(crate) fn timed<T>(stage: &str, f: impl FnOnce() -> T) -> T {
    let start = std::time::Instant::now();
    let value = f();
    if std::env::var_os("CONVERTINE_PROFILE").is_some()
        || std::env::var_os("CONVERTER_PROFILE").is_some()
    {
        eprintln!(
            "PROFILE {}",
            serde_json::json!({"stage":stage,"ms":start.elapsed().as_secs_f64()*1000.0,"codec_threads":crate::current_codec_threads()})
        );
    }
    value
}
