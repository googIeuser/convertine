use crate::{Error, Result};
use std::{
    io::{Read, Seek, SeekFrom},
    path::Path,
};
pub(crate) fn stage_bytes(
    dir: &Path,
    data: &[u8],
    write: impl FnOnce(&mut std::fs::File, &[u8]) -> std::io::Result<()>,
) -> Result<(tempfile::NamedTempFile, Vec<u8>)> {
    let mut temp = tempfile::Builder::new()
        .prefix(crate::TEMP_PREFIX)
        .suffix(".partial")
        .tempfile_in(std::fs::canonicalize(dir)?)?;
    fs2::FileExt::lock_exclusive(temp.as_file())?;
    write(temp.as_file_mut(), data)?;
    temp.as_file().sync_all()?;
    // Read through the owning Windows handle while the exclusive byte-range lock is held.
    temp.as_file_mut().seek(SeekFrom::Start(0))?;
    let mut disk = Vec::new();
    temp.as_file_mut().read_to_end(&mut disk)?;
    if disk != data {
        return Err(Error::Verification("Disk bytes differ".into()));
    }
    Ok((temp, disk))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn disk_full_after_a_partial_write_leaves_source_and_existing_output_untouched() {
        let d = tempfile::tempdir().unwrap();
        let source = d.path().join("source.png");
        let output = d.path().join("output.png");
        std::fs::write(&source, b"source bytes").unwrap();
        std::fs::write(&output, b"existing output").unwrap();
        let result = stage_bytes(d.path(), b"verified encoded bytes", |f, bytes| {
            use std::io::Write;
            f.write_all(&bytes[..5])?;
            Err(std::io::Error::from_raw_os_error(112))
        });
        assert!(matches!(result, Err(crate::Error::Io(_))));
        assert_eq!(std::fs::read(source).unwrap(), b"source bytes");
        assert_eq!(std::fs::read(output).unwrap(), b"existing output");
        assert_eq!(std::fs::read_dir(d.path()).unwrap().count(), 2);
    }
}
