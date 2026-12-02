mod encoding;
pub use encoding::csv_encoding;
mod structured;
mod table;
mod xlsx;
use crate::{Conversion, Error, Format, Request, Result, staging};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::Read,
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NestedStrategy {
    #[default]
    Reject,
    Flatten,
    JsonCells,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct DataOptions {
    pub nested: NestedStrategy,
    pub sheet: Option<String>,
}
/// Whole-file text decode with the same strict detection as CSV input:
/// BOM, then UTF-8, then Windows-1254 (Turkish) or Windows-1252.
pub(crate) fn read_text(path: &Path) -> Result<String> {
    // TSV skips delimiter sniffing; only the encoding decision is used.
    let (encoding, _) = csv_encoding(path, Format::Tsv)?;
    let mut text = String::new();
    encoding::StrictReader::new(fs::File::open(path)?, encoding).read_to_string(&mut text)?;
    Ok(text)
}
pub(super) fn err(e: impl ToString) -> Error {
    Error::Input(e.to_string())
}
pub(super) fn check(c: &AtomicBool) -> Result<()> {
    if c.load(Ordering::Acquire) {
        Err(Error::Cancelled)
    } else {
        Ok(())
    }
}
pub fn detect(path: &Path) -> Result<Option<Format>> {
    let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("");
    if ext.eq_ignore_ascii_case("csv") || ext.eq_ignore_ascii_case("tsv") {
        return Ok(Some(if ext.eq_ignore_ascii_case("tsv") {
            Format::Tsv
        } else {
            Format::Csv
        }));
    }
    let mut file = fs::File::open(path)?;
    let mut b = Vec::new();
    file.by_ref().take(65536).read_to_end(&mut b)?;
    if b.starts_with(b"PK\x03\x04") {
        let mut z = zip::ZipArchive::new(file).map_err(err)?;
        if z.by_name("xl/workbook.xml").is_ok() {
            return Ok(Some(Format::Xlsx));
        }
        return Ok(None);
    }
    let text = match std::str::from_utf8(&b) {
        Ok(text) => text,
        Err(e) if e.error_len().is_none() => {
            std::str::from_utf8(&b[..e.valid_up_to()]).map_err(err)?
        }
        Err(_) => return Ok(None),
    };
    if text
        .chars()
        .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t' | '\u{feff}'))
    {
        return Ok(None);
    }
    let text = text.trim_start_matches('\u{feff}').trim_start();
    if text.starts_with('{')
        || text.starts_with('[')
            && !text.lines().next().unwrap_or("").contains('=')
            && !path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("toml"))
    {
        return Ok(Some(Format::Json));
    }
    if text.starts_with('<') {
        return Ok(Some(Format::Xml));
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let first = text
        .lines()
        .find(|s| !s.trim().is_empty() && !s.trim().starts_with('#'))
        .unwrap_or("");
    if first.contains('=') && (ext == "toml" || !first.contains(',') && !first.contains('\t')) {
        return Ok(Some(Format::Toml));
    }
    if text.starts_with("---")
        || first.contains(": ")
        || first.starts_with("- ")
        || matches!(ext.as_str(), "yaml" | "yml")
    {
        return Ok(Some(Format::Yaml));
    }
    for (delimiter, format) in [(b'\t', Format::Tsv), (b',', Format::Csv)] {
        let mut reader = csv::ReaderBuilder::new()
            .has_headers(false)
            .delimiter(delimiter)
            .from_reader(b.as_slice());
        if reader
            .records()
            .next()
            .is_some_and(|r| r.is_ok_and(|r| r.len() > 1))
        {
            return Ok(Some(format));
        }
    }
    if matches!(ext.as_str(), "csv" | "tsv") {
        return Ok(Some(if ext == "csv" {
            Format::Csv
        } else {
            Format::Tsv
        }));
    }
    Ok(None)
}
pub fn convert_request(req: &Request, cancel: &AtomicBool) -> Result<Conversion> {
    check(cancel)?;
    if req.inputs.len() != 1 {
        return Err(Error::Usage("Data needs one input".into()));
    }
    let input = &req.inputs[0];
    let from = detect(input)?.ok_or_else(|| Error::Unsupported("Data input".into()))?;
    fs::create_dir_all(&req.output_dir)?;
    let stage = staging::FileStage::new(&req.output_dir)?;
    let to = req.to;
    let mut lossless = true;
    let mut notice = String::new();
    match (from, to) {
        (Format::Csv | Format::Tsv, Format::Csv | Format::Tsv) => {
            table::transcode(input, stage.path(), from, to, cancel)?
        }
        (Format::Csv | Format::Tsv, Format::Json) => {
            table::to_json(input, stage.path(), from, cancel)?
        }
        (Format::Csv, Format::Xlsx) => xlsx::from_csv(input, stage.path(), cancel)?,
        (Format::Xlsx, Format::Csv) => {
            xlsx::to_csv(
                input,
                stage.path(),
                req.options.data.sheet.as_deref(),
                cancel,
            )?;
            lossless = false;
            notice="Only selected sheet values; formulas, styles, cell types and other sheets are not retained.".into();
        }
        (Format::Json, Format::Csv) => {
            let value = structured::load(input, from, cancel)?;
            table::from_json(&value, stage.path(), &req.options.data, cancel)?;
            lossless = false;
            notice="CSV stores strings; missing/null become empty, nested strategies change structure; types are not recoverable.".into();
        }
        (
            Format::Json | Format::Yaml | Format::Toml | Format::Xml,
            Format::Json | Format::Yaml | Format::Toml,
        ) => {
            let mut value = structured::load(input, from, cancel)?;
            if to == Format::Yaml && structured::yaml_numbers(&mut value) {
                lossless = false;
                notice = "Arbitrary precision integers preserved as exact decimal strings; numeric type changed.".into();
            }
            structured::save(&value, stage.path(), to)?;
            let reopened = structured::load(stage.path(), to, cancel)?;
            if value != reopened {
                if to != Format::Toml || !structured::same_value(&value, &reopened) {
                    return Err(Error::Verification("Structured data equality".into()));
                }
                // Same numeric values, different decimal spelling (TOML floats are f64).
                lossless = false;
                notice = "Decimal numbers were rewritten as double-precision floats (1.50 → 1.5). Numeric values were verified equal.".into();
            }
            if from == Format::Xml {
                lossless = false;
                notice="XML maps attributes to @name, text to #text, repeated children to arrays. Mixed child ordering/comments/namespaces are not preserved.".into();
            }
        }
        _ => return Err(Error::Unsupported(format!("Data {from:?}→{to:?}"))),
    }
    if matches!(from, Format::Csv | Format::Tsv) {
        let (e, d) = csv_encoding(input, from)?;
        notice.push_str(&format!(
            " Encoding: {}; delimiter: {}.",
            e.name(),
            char::from(d)
        ));
    }
    // Re-open every output. CSV/JSON streaming pairs also compare row digests.
    match to {
        Format::Csv | Format::Tsv => table::rows(stage.path(), to, cancel, |_| Ok(()))?,
        Format::Xlsx => {
            let verify = staging::FileStage::new(&req.output_dir)?;
            xlsx::to_csv(stage.path(), verify.path(), None, cancel)?;
            let digest = |path: &Path| -> Result<String> {
                use sha2::{Digest, Sha256};
                let mut hash = Sha256::new();
                table::rows(path, Format::Csv, cancel, |r| {
                    for cell in r {
                        hash.update((cell.len() as u64).to_le_bytes());
                        hash.update(cell.as_bytes());
                    }
                    hash.update(b"\xff");
                    Ok(())
                })?;
                Ok(format!("{:x}", hash.finalize()))
            };
            if digest(input)? != digest(verify.path())? {
                return Err(Error::Verification("CSV/XLSX cell equality".into()));
            }
        }
        Format::Json if matches!(from, Format::Csv | Format::Tsv) => {
            let actual = verify_json_array(stage.path(), cancel)?;
            use sha2::{Digest, Sha256};
            let mut hash = Sha256::new();
            let mut headers = Vec::new();
            table::rows(input, from, cancel, |r| {
                if headers.is_empty() {
                    headers = r.iter().map(str::to_owned).collect();
                } else {
                    let map = headers
                        .iter()
                        .cloned()
                        .zip(r.iter().map(str::to_owned))
                        .collect::<std::collections::BTreeMap<_, _>>();
                    hash.update(serde_json::to_vec(&map).map_err(err)?);
                    hash.update(b"\n");
                }
                Ok(())
            })?;
            if actual != format!("{:x}", hash.finalize()) {
                return Err(Error::Verification("CSV/JSON field equality".into()));
            }
        }
        _ => {
            structured::load(stage.path(), to, cancel)?;
        }
    }
    check(cancel)?;
    let output_bytes = fs::metadata(stage.path())?.len();
    let (output, skipped) = stage.publish(
        &req.output_dir.join(req.output_name(to.extension())?),
        req.conflict,
        &req.inputs,
        cancel,
    )?;
    Ok(Conversion {
        output,
        input_bytes: fs::metadata(input)?.len(),
        output_bytes,
        skipped,
        lossless,
        message: format!(
            "Output parsed and verified. {notice} {}",
            crate::LOSSLESS_NOTICE
        ),
    })
}
fn verify_json_array(path: &Path, cancel: &AtomicBool) -> Result<String> {
    use serde::de::{SeqAccess, Visitor};
    use sha2::{Digest, Sha256};
    struct Rows<'a>(&'a AtomicBool);
    impl<'de> Visitor<'de> for Rows<'_> {
        type Value = String;
        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("JSON array of string rows")
        }
        fn visit_seq<A: SeqAccess<'de>>(self, mut a: A) -> std::result::Result<String, A::Error> {
            let mut hash = Sha256::new();
            while let Some(row) = a.next_element::<std::collections::BTreeMap<String, String>>()? {
                hash.update(serde_json::to_vec(&row).map_err(serde::de::Error::custom)?);
                hash.update(b"\n");
                if self.0.load(Ordering::Acquire) {
                    return Err(serde::de::Error::custom("Cancelled"));
                }
            }
            Ok(format!("{:x}", hash.finalize()))
        }
    }
    let mut d =
        serde_json::Deserializer::from_reader(std::io::BufReader::new(fs::File::open(path)?));
    let hash = serde::de::Deserializer::deserialize_seq(&mut d, Rows(cancel)).map_err(|e| {
        if cancel.load(Ordering::Acquire) {
            Error::Cancelled
        } else {
            err(e)
        }
    })?;
    d.end().map_err(err)?;
    Ok(hash)
}

#[cfg(test)]
mod cancel_regression {
    use super::*;
    #[test]
    fn json_verification_cancellation_is_not_input_error() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("x.json");
        fs::write(&p, r#"[{"a":"b"}]"#).unwrap();
        assert!(matches!(
            verify_json_array(&p, &AtomicBool::new(true)),
            Err(Error::Cancelled)
        ));
    }
}
