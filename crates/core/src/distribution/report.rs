use crate::{Error, Result};
use std::{
    io::{Read, Write},
    path::Path,
};
/// Redaction is conservative: entire path-bearing log lines are removed.
pub fn redact(s: &str) -> String {
    s.lines()
        .map(|line| {
            if let Ok(mut value @ (serde_json::Value::Object(_) | serde_json::Value::Array(_))) =
                serde_json::from_str::<serde_json::Value>(line)
            {
                redact_value(&mut value);
                return serde_json::to_string(&value).unwrap_or_else(|_| "[redacted log]".into());
            }
            let untrusted_error = line.split(|c: char| !c.is_alphanumeric()).any(|word| {
                matches!(
                    word.to_ascii_lowercase().as_str(),
                    "error" | "failed" | "panic"
                )
            });
            let path = untrusted_error
                || line.contains(":\\")
                || line.contains(":/")
                || line.contains(r"\\")
                || line.split_whitespace().any(|w| {
                    w.trim_start_matches(['\"', '\'', '(', ':'])
                        .starts_with('/')
                        && w.len() > 1
                        || w.contains('\\')
                        || w.contains('/') && w != "/"
                        || w.trim_matches(|c: char| !c.is_alphanumeric() && c != '.')
                            .rsplit_once('.')
                            .is_some_and(|(stem, ext)| {
                                !stem.is_empty()
                                    && ext.len() >= 2
                                    && ext.chars().all(char::is_alphabetic)
                            })
                });
            if path {
                "[redacted path-bearing line]".to_owned()
            } else {
                line.to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}
pub fn build_report(
    logs: &Path,
    output: &Path,
    include_paths: bool,
    inventory: &serde_json::Value,
) -> Result<()> {
    let destination = output
        .parent()
        .ok_or_else(|| Error::Usage("Report destination".into()))?;
    let stage = crate::staging::FileStage::new(destination)?;
    let file = std::fs::File::options()
        .write(true)
        .truncate(true)
        .open(stage.path())?;
    let mut zip = zip::ZipWriter::new(file);
    let opt = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    let sanitize = |s: String| if include_paths { s } else { redact(&s) };
    let mut summary = serde_json::json!({"app":"Convertine","version":env!("CARGO_PKG_VERSION"),"os":std::env::consts::OS,"arch":std::env::consts::ARCH,"logical_cores":crate::logical_cores(),"engines":inventory,"paths_included":include_paths,"privacy":"Local report; no file contents, queue, profiles or settings database included"});
    if !include_paths {
        redact_value(&mut summary);
    }
    zip.start_file("system.json", opt)
        .map_err(|e| Error::Input(e.to_string()))?;
    zip.write_all(
        serde_json::to_string_pretty(&summary)
            .map_err(|e| Error::Input(e.to_string()))?
            .as_bytes(),
    )?;
    if logs.is_dir() {
        let mut files = std::fs::read_dir(logs)?
            .filter_map(|e| e.ok())
            .filter(|e| {
                e.file_type().is_ok_and(|t| t.is_file() && !t.is_symlink())
                    && [
                        "convertine.log",
                        "convertine.log.1",
                        "convertine.log.2",
                        "convertine.log.3",
                    ]
                    .contains(&e.file_name().to_string_lossy().as_ref())
            })
            .collect::<Vec<_>>();
        files.sort_by_key(|e| e.file_name());
        for (i, e) in files.into_iter().take(4).enumerate() {
            let mut bytes = Vec::new();
            std::fs::File::open(e.path())?
                .take(2 * 1024 * 1024)
                .read_to_end(&mut bytes)?;
            let data = String::from_utf8_lossy(&bytes).into_owned();
            zip.start_file(format!("logs/{i}.log"), opt)
                .map_err(|e| Error::Input(e.to_string()))?;
            zip.write_all(sanitize(data).as_bytes())?;
        }
    }
    zip.finish().map_err(|e| Error::Input(e.to_string()))?;
    stage.publish(
        output,
        crate::Conflict::Rename,
        &[],
        &std::sync::atomic::AtomicBool::new(false),
    )?;
    Ok(())
}

fn redact_value(v: &mut serde_json::Value) {
    match v {
        serde_json::Value::String(s) => *s = redact(s),
        serde_json::Value::Array(a) => {
            for v in a {
                redact_value(v)
            }
        }
        serde_json::Value::Object(m) => {
            for (key, v) in m {
                if matches!(
                    key.to_ascii_lowercase().as_str(),
                    "error"
                        | "panic"
                        | "path"
                        | "input"
                        | "output"
                        | "file"
                        | "filename"
                        | "source"
                        | "root"
                        | "data_dir"
                        | "first_input"
                ) {
                    *v = serde_json::Value::String("[redacted personal data]".into());
                } else {
                    redact_value(v)
                }
            }
        }
        _ => {}
    }
}
