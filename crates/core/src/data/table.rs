use super::{DataOptions, NestedStrategy, check, err};
use crate::{Error, Format, Result};
use serde_json::{Map, Value};
use std::{
    collections::BTreeSet,
    fs,
    io::{Read, Write},
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
};
struct RecordReader {
    input: Box<dyn Read>,
    count: Arc<AtomicUsize>,
}
impl Read for RecordReader {
    fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
        let n = self.input.read(b)?;
        if self.count.fetch_add(n, Ordering::Relaxed) + n > 1024 * 1024 + 8192 {
            return Err(std::io::Error::other("CSV record exceeds 1 MiB"));
        }
        Ok(n)
    }
}
pub fn rows(
    path: &Path,
    format: Format,
    cancel: &AtomicBool,
    mut row: impl FnMut(&csv::StringRecord) -> Result<()>,
) -> Result<()> {
    if fs::metadata(path)?.len() > 128 * 1024 * 1024 * 1024 {
        return Err(Error::Limit("CSV input 128 GiB".into()));
    }
    let (encoding, delimiter) = super::csv_encoding(path, format)?;
    let counter = Arc::new(AtomicUsize::new(0));
    let input = RecordReader {
        input: Box::new(super::encoding::StrictReader::new(
            fs::File::open(path)?,
            encoding,
        )),
        count: counter.clone(),
    };
    let mut reader = csv::ReaderBuilder::new()
        .has_headers(false)
        .delimiter(delimiter)
        .from_reader(input);
    let mut record = csv::StringRecord::new();
    let mut count = 0;
    loop {
        counter.store(0, Ordering::Relaxed);
        check(cancel)?;
        if !reader.read_record(&mut record).map_err(err)? {
            break;
        }
        count += 1;
        if count > 10_000_000 || record.len() > 16384 || record.as_slice().len() > 1024 * 1024 {
            return Err(Error::Limit("CSV rows/columns/record size".into()));
        }
        row(&record)?;
    }
    Ok(())
}
pub fn transcode(
    input: &Path,
    output: &Path,
    from: Format,
    to: Format,
    cancel: &AtomicBool,
) -> Result<()> {
    let mut writer = csv::WriterBuilder::new()
        .delimiter(if to == Format::Tsv { b'\t' } else { b',' })
        .from_path(output)
        .map_err(err)?;
    rows(input, from, cancel, |r| writer.write_record(r).map_err(err))?;
    writer.flush()?;
    Ok(())
}
pub fn to_json(input: &Path, output: &Path, format: Format, cancel: &AtomicBool) -> Result<()> {
    let mut writer = std::io::BufWriter::new(fs::File::create(output)?);
    writer.write_all(b"[")?;
    let mut headers = Vec::new();
    let mut first = true;
    rows(input, format, cancel, |r| {
        if headers.is_empty() {
            headers = r.iter().map(str::to_owned).collect();
            let set = headers.iter().collect::<BTreeSet<_>>();
            if set.len() != headers.len() || headers.iter().any(String::is_empty) {
                return Err(Error::Input("CSV requires unique nonempty headers".into()));
            }
            return Ok(());
        }
        if !first {
            writer.write_all(b",")?;
        }
        first = false;
        let object = headers
            .iter()
            .cloned()
            .zip(r.iter().map(|v| Value::String(v.into())))
            .collect::<Map<_, _>>();
        serde_json::to_writer(&mut writer, &object).map_err(err)?;
        Ok(())
    })?;
    writer.write_all(b"]")?;
    writer.flush()?;
    Ok(())
}
fn flatten(prefix: &str, value: &Value, out: &mut Map<String, Value>, depth: usize) -> Result<()> {
    if depth > 64 {
        return Err(Error::Limit("JSON nesting".into()));
    }
    if let Value::Object(map) = value {
        if map.is_empty() {
            if out.insert(prefix.into(), value.clone()).is_some() {
                return Err(Error::Input("Dotted key collision".into()));
            }
        } else {
            for (k, v) in map {
                let key = if prefix.is_empty() {
                    k.clone()
                } else {
                    format!("{prefix}.{k}")
                };
                flatten(&key, v, out, depth + 1)?;
            }
        }
    } else if out.insert(prefix.into(), value.clone()).is_some() {
        return Err(Error::Input("Dotted key collision".into()));
    }
    Ok(())
}
pub fn from_json(
    value: &Value,
    output: &Path,
    options: &DataOptions,
    cancel: &AtomicBool,
) -> Result<()> {
    let array = value
        .as_array()
        .ok_or_else(|| Error::Unsupported("JSON→CSV requires an array of objects".into()))?;
    if array.is_empty() {
        return Err(Error::Unsupported(
            "Empty JSON array has no CSV headers".into(),
        ));
    }
    let mut records = Vec::new();
    let mut headers = Vec::new();
    for v in array {
        check(cancel)?;
        let object = v
            .as_object()
            .ok_or_else(|| Error::Unsupported("JSON→CSV requires objects".into()))?;
        let mut row = Map::new();
        if options.nested == NestedStrategy::Flatten {
            for (k, v) in object {
                flatten(k, v, &mut row, 0)?;
            }
        } else {
            for (k, v) in object {
                if options.nested == NestedStrategy::Reject && (v.is_object() || v.is_array()) {
                    return Err(Error::Unsupported(
                        "Nested JSON: choose flatten or json_cells".into(),
                    ));
                }
                row.insert(k.clone(), v.clone());
            }
        }
        for key in row.keys() {
            if !headers.contains(key) {
                headers.push(key.clone());
            }
        }
        if headers.len() > 16384 {
            return Err(Error::Limit("CSV columns".into()));
        }
        records.push(row);
    }
    let mut w = csv::Writer::from_path(output).map_err(err)?;
    w.write_record(&headers).map_err(err)?;
    for row in records {
        check(cancel)?;
        w.write_record(headers.iter().map(|h| match row.get(h) {
            None | Some(Value::Null) => String::new(),
            Some(Value::String(s)) => s.clone(),
            Some(v) => v.to_string(),
        }))
        .map_err(err)?;
    }
    w.flush()?;
    Ok(())
}
