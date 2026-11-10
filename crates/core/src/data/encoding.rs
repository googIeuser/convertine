use crate::{Error, Format, Result};
use encoding_rs::{Encoding, UTF_8, UTF_16BE, UTF_16LE, WINDOWS_1252, WINDOWS_1254};
use std::{
    fs,
    io::{self, BufRead, BufReader, Read},
    path::Path,
};
pub fn csv_encoding(path: &Path, format: Format) -> Result<(&'static Encoding, u8)> {
    let mut b = Vec::new();
    fs::File::open(path)?.take(65536).read_to_end(&mut b)?;
    // Validate every byte, including code points spanning an I/O block. Sampling
    // can select a delimiter, but must never decide whether decoding is lossless.
    let bom = if b.starts_with(&[0xef, 0xbb, 0xbf]) {
        Some(UTF_8)
    } else if b.starts_with(&[0xff, 0xfe]) {
        Some(UTF_16LE)
    } else if b.starts_with(&[0xfe, 0xff]) {
        Some(UTF_16BE)
    } else {
        None
    };
    let (valid_utf8, turkish) = validate(path, bom.unwrap_or(UTF_8))?;
    let encoding = if valid_utf8 {
        bom.unwrap_or(UTF_8)
    } else if bom.is_some() {
        return Err(Error::Input("Invalid text encoding".into()));
    } else if turkish {
        WINDOWS_1254
    } else {
        WINDOWS_1252
    };
    if !validate(path, encoding)?.0 {
        return Err(Error::Input("Invalid text encoding".into()));
    }
    if format == Format::Tsv {
        return Ok((encoding, b'\t'));
    }
    let (text, _, _) = encoding.decode(&b);
    let mut best = (if format == Format::Tsv { b'\t' } else { b',' }, 1);
    for delimiter in *b"\t;," {
        let mut reader = csv::ReaderBuilder::new()
            .has_headers(false)
            .delimiter(delimiter)
            .from_reader(text.as_bytes());
        let records = reader
            .records()
            .take(8)
            .collect::<std::result::Result<Vec<_>, _>>();
        if let Ok(records) = records
            && let Some(first) = records.first()
            && first.len() > 1
            && records.iter().all(|r| r.len() == first.len())
        {
            best = (delimiter, first.len());
            break;
        }
    }
    Ok((encoding, best.0))
}

// Preflight chooses one encoding for the entire input. Actual reads must use
// that encoding strictly too: a BOM-sniffing, replacement-based adapter could
// override it or silently alter a file modified after preflight.
pub(super) struct StrictReader<R> {
    input: BufReader<R>,
    decoder: encoding_rs::Decoder,
    output: [u8; 65536],
    start: usize,
    end: usize,
    finished: bool,
}
impl<R: Read> StrictReader<R> {
    pub(super) fn new(input: R, encoding: &'static Encoding) -> Self {
        Self {
            input: BufReader::new(input),
            decoder: encoding.new_decoder_with_bom_removal(),
            output: [0; 65536],
            start: 0,
            end: 0,
            finished: false,
        }
    }
}
impl<R: Read> Read for StrictReader<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        while self.start == self.end && !self.finished {
            let input = self.input.fill_buf()?;
            let eof = input.is_empty();
            let (status, consumed, written) =
                self.decoder
                    .decode_to_utf8_without_replacement(input, &mut self.output, eof);
            self.input.consume(consumed);
            if matches!(status, encoding_rs::DecoderResult::Malformed(..)) {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "Invalid text encoding",
                ));
            }
            self.finished = eof && status == encoding_rs::DecoderResult::InputEmpty;
            self.start = 0;
            self.end = written;
        }
        let n = buf.len().min(self.end - self.start);
        buf[..n].copy_from_slice(&self.output[self.start..self.start + n]);
        self.start += n;
        Ok(n)
    }
}

fn validate(path: &Path, encoding: &'static Encoding) -> Result<(bool, bool)> {
    let mut file = fs::File::open(path)?;
    let mut decoder = encoding.new_decoder_with_bom_removal();
    let mut input = [0; 65536];
    let mut output = [0; 262144];
    let (mut valid, mut turkish) = (true, false);
    loop {
        let n = file.read(&mut input)?;
        turkish |= input[..n]
            .iter()
            .any(|c| matches!(c, 0xd0 | 0xdd | 0xde | 0xf0 | 0xfd | 0xfe));
        let mut used = 0;
        loop {
            let (status, read, _, errors) =
                decoder.decode_to_utf8(&input[used..n], &mut output, n == 0);
            valid &= !errors;
            used += read;
            if status == encoding_rs::CoderResult::InputEmpty {
                break;
            }
        }
        if n == 0 {
            return Ok((valid, turkish));
        }
    }
}
