use crate::{Error, Result};
use std::io::{Read, Write};
/// The archive's declared size is not a trust boundary. Stop on actual bytes.
pub(crate) fn read(input: impl Read, output: &mut impl Write, limit: u64) -> Result<u64> {
    let n = std::io::copy(&mut input.take(limit.saturating_add(1)), output)?;
    if n > limit {
        return Err(Error::Limit("ZIP actual payload exceeds limit".into()));
    }
    Ok(n)
}
