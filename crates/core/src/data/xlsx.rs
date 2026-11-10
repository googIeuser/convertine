use super::{check, err, table};
use crate::{Error, Format, Result};
use calamine::Reader;
use std::{fs, path::Path, sync::atomic::AtomicBool};
pub fn validate_zip(path: &Path) -> Result<()> {
    if fs::metadata(path)?.len() > 512 * 1024 * 1024 {
        return Err(Error::Limit("XLSX compressed size".into()));
    }
    let mut zip = zip::ZipArchive::new(fs::File::open(path)?).map_err(err)?;
    if zip.len() > 10000 {
        return Err(Error::Limit("XLSX entry count".into()));
    }
    let mut size = 0;
    let mut actual_total = 0u64;
    for i in 0..zip.len() {
        let mut e = zip.by_index(i).map_err(err)?;
        size += e.size();
        if e.size() > 64 * 1024 * 1024
            || size > 256 * 1024 * 1024
            || e.size() > e.compressed_size().max(1) * 1000
        {
            return Err(Error::Limit("XLSX uncompressed size/ratio".into()));
        }
        actual_total += crate::bounded::read(&mut e, &mut std::io::sink(), 64 * 1024 * 1024)?;
        if actual_total > 256 * 1024 * 1024 {
            return Err(Error::Limit("XLSX actual total XML size".into()));
        }
    }
    Ok(())
}
pub fn from_csv(input: &Path, output: &Path, cancel: &AtomicBool) -> Result<()> {
    let mut book = rust_xlsxwriter::Workbook::new();
    let sheet = book.add_worksheet_with_constant_memory().map_err(err)?;
    let blank = rust_xlsxwriter::Format::new().set_num_format("@");
    let mut index = 0;
    table::rows(input, Format::Csv, cancel, |record| {
        if index >= 1048576 {
            return Err(Error::Limit("XLSX row count".into()));
        }
        for (col, v) in record.iter().enumerate() {
            if v.is_empty() {
                sheet.write_blank(index, col as u16, &blank).map_err(err)?;
            } else {
                sheet.write_string(index, col as u16, v).map_err(err)?;
            }
        }
        index += 1;
        Ok(())
    })?;
    book.save(output).map_err(err)?;
    validate_zip(output)?;
    Ok(())
}
pub fn to_csv(input: &Path, output: &Path, sheet: Option<&str>, cancel: &AtomicBool) -> Result<()> {
    validate_zip(input)?;
    let mut book: calamine::Xlsx<_> = calamine::open_workbook(input).map_err(err)?;
    let name = sheet
        .map(str::to_owned)
        .or_else(|| book.sheet_names().first().cloned())
        .ok_or_else(|| Error::Input("XLSX sheet missing".into()))?;
    let mut reader = book.worksheet_cells_reader(&name).map_err(err)?;
    let dims = reader.dimensions();
    let end_row = dims.end.0;
    let columns = dims.end.1 as usize + 1;
    if end_row >= 1048576 || columns > 16384 || (end_row as u64 + 1) * columns as u64 > 5_000_000 {
        return Err(Error::Limit("XLSX output grid 5 million cells".into()));
    }
    let mut writer = csv::WriterBuilder::new()
        .flexible(true)
        .from_path(output)
        .map_err(err)?;
    let mut row = 0u32;
    let mut values = vec![String::new(); columns];
    let mut previous = None;
    let mut count = 0;
    while let Some(cell) = reader.next_cell().map_err(err)? {
        check(cancel)?;
        count += 1;
        let (r, c) = cell.get_position();
        if count > 5_000_000 || r >= 1048576 || c >= 16384 {
            return Err(Error::Limit("XLSX cell limits".into()));
        }
        while row < r {
            writer.write_record(&values).map_err(err)?;
            values.fill(String::new());
            row += 1;
        }
        if previous.is_some_and(|p| p >= (r, c)) || c as usize >= columns || r > end_row {
            return Err(Error::Input("XLSX unordered/duplicate cells".into()));
        }
        previous = Some((r, c));
        values[c as usize] = match calamine::Data::from(cell.get_value().clone()) {
            calamine::Data::DateTime(date) if date.is_datetime() => {
                let (y, m, d, h, min, sec, ms) = date.to_ymd_hms_milli();
                if (h, min, sec, ms) == (0, 0, 0, 0) {
                    format!("{y:04}-{m:02}-{d:02}")
                } else {
                    format!("{y:04}-{m:02}-{d:02}T{h:02}:{min:02}:{sec:02}.{ms:03}")
                }
            }
            other => other.to_string(),
        };
    }
    while row <= end_row {
        check(cancel)?;
        writer.write_record(&values).map_err(err)?;
        values.fill(String::new());
        row += 1;
    }
    writer.flush()?;
    Ok(())
}
