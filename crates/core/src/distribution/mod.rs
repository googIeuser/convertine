mod logging;
mod notifications;
pub use notifications::*;
mod preferences;
mod report;
use crate::{Error, Result};
pub use logging::*;
pub use preferences::*;
pub use report::*;
use std::path::{Path, PathBuf};
#[derive(Clone, serde::Serialize)]
pub struct AppPaths {
    pub portable: bool,
    pub data: PathBuf,
}
impl AppPaths {
    pub fn for_executable(exe: &Path, installed_data: &Path) -> Result<Self> {
        let parent = exe
            .parent()
            .ok_or_else(|| Error::Usage("Executable parent".into()))?;
        let portable_root = if parent.file_name().is_some_and(|n| n == "cli")
            && parent
                .parent()
                .is_some_and(|p| p.join("portable.flag").is_file())
        {
            parent
                .parent()
                .ok_or_else(|| Error::Usage("Portable parent".into()))?
        } else {
            parent
        };
        let portable = portable_root.join("portable.flag").is_file();
        Ok(Self {
            portable,
            data: if portable {
                portable_root.join("data")
            } else {
                installed_data.into()
            },
        })
    }
    pub fn current() -> Result<Self> {
        let installed = std::env::var_os("CONVERTINE_DATA_DIR")
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var_os("APPDATA").map(|p| PathBuf::from(p).join("com.convertine.desktop"))
            })
            .ok_or_else(|| Error::Usage("APPDATA unavailable".into()))?;
        let paths = Self::for_executable(&std::env::current_exe()?, &installed)?;
        if !paths.data.is_absolute() {
            return Err(Error::Usage("Data directory must be absolute".into()));
        }
        Ok(paths)
    }
}
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Release {
    pub tag_name: String,
    pub html_url: String,
    #[serde(default)]
    pub update_available: bool,
}
pub fn release_from_json(s: &str) -> Result<Release> {
    let mut release: Release = serde_json::from_str(s).map_err(|e| Error::Input(e.to_string()))?;
    if !release
        .html_url
        .starts_with("https://github.com/googIeuser/convertine/releases/tag/")
        || release.tag_name.len() > 200
    {
        return Err(Error::Input("Unexpected release URL".into()));
    }
    let tag = release.tag_name.trim_start_matches('v');
    let normalized = if tag.split('.').count() == 2 {
        format!("{tag}.0")
    } else {
        tag.to_owned()
    };
    let latest = semver::Version::parse(&normalized).map_err(|e| Error::Input(e.to_string()))?;
    let current = semver::Version::parse(env!("CARGO_PKG_VERSION"))
        .map_err(|e| Error::Input(e.to_string()))?;
    release.update_available = latest.cmp_precedence(&current).is_gt();
    Ok(release)
}
/// Only invoked by the explicit Check for updates action. No background network task.
pub fn check_update() -> Result<Release> {
    use std::io::Read;
    let response = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(15))
        .build()
        .map_err(|e| Error::Input(e.to_string()))?
        .get("https://api.github.com/repos/googIeuser/convertine/releases/latest")
        .header("User-Agent", "Convertine")
        .header("Accept", "application/vnd.github+json")
        .send()
        .and_then(|r| r.error_for_status())
        .map_err(|e| Error::Input(e.to_string()))?;
    let mut json = String::new();
    response.take(1024 * 1024).read_to_string(&mut json)?;
    release_from_json(&json)
}

pub fn batch_output(root: &Path, input: &Path, output: &Path, keep: bool) -> Result<PathBuf> {
    if !keep {
        return Ok(output.into());
    }
    let root = std::fs::canonicalize(root)?;
    let input = std::fs::canonicalize(input)?;
    let parent = input
        .parent()
        .ok_or_else(|| Error::Input("Source parent".into()))?;
    let relative = parent
        .strip_prefix(root)
        .map_err(|_| Error::Usage("Input outside batch root".into()))?;
    Ok(output.join(relative))
}
