pub(crate) static MEMORY_MIB: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(1024);
use crate::{Error, Result};
#[derive(Debug, Clone, Copy)]
pub struct ResourceLimits {
    pub decoded_bytes: u64,
    pub header_bytes: u64,
}
impl Default for ResourceLimits {
    fn default() -> Self {
        Self {
            decoded_bytes: 1024 * 1024 * 1024,
            header_bytes: 1024 * 1024,
        }
    }
}
impl ResourceLimits {
    pub fn current() -> Result<Self> {
        let mut limits = Self {
            decoded_bytes: MEMORY_MIB.load(std::sync::atomic::Ordering::Acquire) * 1024 * 1024,
            ..Self::default()
        };
        if let Some(value) = std::env::var_os("CONVERTINE_MEMORY_MIB")
            .or_else(|| std::env::var_os("CONVERTER_MEMORY_MIB"))
        {
            let mib = value
                .to_str()
                .and_then(|v| v.parse::<u64>().ok())
                .filter(|n| (16..=4096).contains(n))
                .ok_or_else(|| Error::Usage("CONVERTER_MEMORY_MIB must be 16–4096".into()))?;
            limits.decoded_bytes = mib * 1024 * 1024;
        }
        Ok(limits)
    }
    pub fn estimate(&self, w: u32, h: u32, channels: u8, bits: u8) -> Result<u64> {
        let bytes = u64::from(w)
            .checked_mul(u64::from(h))
            .and_then(|n| n.checked_mul(u64::from(channels)))
            .and_then(|n| n.checked_mul(u64::from(bits.div_ceil(8))))
            .ok_or_else(|| Error::Limit("Decoded size overflow".into()))?;
        if w == 0 || h == 0 || bytes > self.decoded_bytes {
            return Err(Error::Limit(format!(
                "Decoded data is {bytes} bytes; budget is {} bytes",
                self.decoded_bytes
            )));
        }
        Ok(bytes)
    }
}
