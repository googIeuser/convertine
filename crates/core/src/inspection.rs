use crate::*;
use serde::Serialize;
use std::{
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
};
#[derive(Serialize)]
pub struct Inspection {
    pub path: PathBuf,
    pub info: Option<FileInfo>,
    pub targets: Vec<Format>,
    pub error: Option<String>,
    pub recommendations: Vec<profiles::Recommendation>,
}
pub fn inspect_row(
    path: &Path,
    manager: &external::EngineManager,
    cancel: &AtomicBool,
) -> Inspection {
    let result = (|| -> Result<(FileInfo, Vec<Format>, Vec<profiles::Recommendation>)> {
        let info = inspect_cancellable(path, cancel)?;
        let reg = if info.format == Format::Pdf {
            Registry::with_pdfium(manager).documents(manager)
        } else if info.media.is_some() {
            Registry::with_media(manager, cancel)?.documents(manager)
        } else {
            Registry::with_documents(manager)
        };
        let targets = if info.format == Format::Pdf {
            reg.pdf_targets()
        } else if let Some(m) = &info.media {
            let c = media::Catalog::discover(manager, cancel)?;
            reg.media_targets(m, &c)
        } else {
            reg.targets(info.format)
        };
        let recommendations = profiles::recommendations(&reg, info.format)
            .into_iter()
            .filter(|r| targets.contains(&r.target))
            .collect();
        Ok((info, targets, recommendations))
    })();
    match result {
        Ok((info, targets, recommendations)) => Inspection {
            recommendations,
            path: path.into(),
            info: Some(info),
            targets,
            error: None,
        },
        Err(e) => Inspection {
            path: path.into(),
            info: None,
            targets: vec![],
            error: Some(e.to_string()),
            recommendations: vec![],
        },
    }
}
