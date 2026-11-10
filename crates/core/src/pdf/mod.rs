mod native;
mod registry;
mod render;
use crate::{Conflict, Error, Result};
pub use native::*;
pub use render::*;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    Merge,
    Select,
    Rotate,
    Split,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PdfRequest {
    pub inputs: Vec<PathBuf>,
    pub output: PathBuf,
    pub action: Action,
    pub pages: Vec<u32>,
    pub degrees: i32,
    pub conflict: Conflict,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct PdfOptions {
    pub action: Option<Action>,
    pub pages: Vec<u32>,
    pub degrees: i32,
}
pub fn parse_pages(text: &str) -> Result<Vec<u32>> {
    let mut result = Vec::new();
    if text.trim().is_empty() {
        return Ok(result);
    }
    for part in text.split(',') {
        let p = part.trim();
        let (a, b) = if let Some((a, b)) = p.split_once('-') {
            (a.trim(), b.trim())
        } else {
            (p, p)
        };
        let a = a
            .parse::<u32>()
            .map_err(|_| Error::Usage("Page range".into()))?;
        let b = b
            .parse::<u32>()
            .map_err(|_| Error::Usage("Page range".into()))?;
        if a == 0 || b < a || b - a > 10000 {
            return Err(Error::Usage(
                "Pages start at 1; range limit is 10000".into(),
            ));
        }
        result.extend(a..=b);
        if result.len() > 10000 {
            return Err(Error::Limit("PDF page selection limit is 10000".into()));
        }
    }
    Ok(result)
}
