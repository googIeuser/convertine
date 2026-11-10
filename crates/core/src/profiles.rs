mod import;
mod usage;
use crate::{Conflict, Error, Format, Options, Registry, Request, Result};
pub use import::*;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::{
    path::{Path, PathBuf},
    sync::Mutex,
};
pub use usage::*;
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Profile {
    pub name: String,
    pub filters: Vec<Format>,
    pub to: Format,
    pub options: Options,
    pub output_dir: Option<PathBuf>,
    pub naming: String,
    pub conflict: Conflict,
    #[serde(default)]
    pub builtin: bool,
}
impl Profile {
    pub fn validate(&self) -> Result<()> {
        self.options.validate()?;
        if self.name.trim().is_empty()
            || self.name.len() > 200
            || self.filters.is_empty()
            || self.filters.len() > 64
        {
            return Err(Error::Usage("Profile name/filters".into()));
        }
        let name = self
            .naming
            .replace("{stem}", "sample")
            .replace("{format}", self.to.extension());
        if self.naming.len() > 200
            || name.contains(['{', '}'])
            || crate::archive::safe_path(&name)?.components().count() != 1
        {
            return Err(Error::Usage(
                "Naming accepts {stem}/{format} in a single safe filename".into(),
            ));
        }
        if self.output_dir.as_ref().is_some_and(|p| !p.is_absolute()) {
            return Err(Error::Usage("Profile output must be absolute".into()));
        }
        Ok(())
    }
    pub fn request(&self, input: &Path) -> Result<Request> {
        self.request_cancellable(input, &std::sync::atomic::AtomicBool::new(false))
    }
    pub fn request_cancellable(
        &self,
        input: &Path,
        cancel: &std::sync::atomic::AtomicBool,
    ) -> Result<Request> {
        let info = crate::inspect_cancellable(input, cancel)?;
        self.request_for_info(input, &info)
    }
    pub fn request_for_info(&self, input: &Path, info: &crate::FileInfo) -> Result<Request> {
        self.validate()?;
        if !self.filters.contains(&info.format) {
            return Err(Error::Unsupported(
                "File does not match profile filters".into(),
            ));
        }
        let stem = input
            .file_stem()
            .ok_or_else(|| Error::Input("Input name".into()))?
            .to_string_lossy();
        let mut options = self.options.clone();
        options.output_stem = Some(crate::staging::sanitize_output_stem(
            &self
                .naming
                .replace("{stem}", &stem)
                .replace("{format}", self.to.extension()),
        )?);
        options.validate()?;
        Ok(Request {
            inputs: vec![input.into()],
            to: self.to,
            options,
            output_dir: self.output_dir.clone().unwrap_or_else(|| {
                input
                    .parent()
                    .unwrap_or(Path::new("."))
                    .join(crate::DEFAULT_OUTPUT_DIR)
            }),
            conflict: self.conflict,
        })
    }
}
pub struct ProfileStore {
    db: Mutex<Connection>,
}
impl ProfileStore {
    pub fn default_path() -> Result<PathBuf> {
        if let Some(p) = std::env::var_os("CONVERTINE_SETTINGS_DB") {
            return Ok(p.into());
        }
        Ok(crate::distribution::AppPaths::current()?
            .data
            .join("settings.sqlite"))
    }

    pub fn open(path: &Path) -> Result<Self> {
        if let Some(p) = path.parent() {
            std::fs::create_dir_all(p)?;
        }
        let db = Connection::open(path)?;
        db.busy_timeout(std::time::Duration::from_secs(5))?;
        db.execute_batch("PRAGMA journal_mode=WAL;CREATE TABLE IF NOT EXISTS settings(key TEXT PRIMARY KEY,value TEXT NOT NULL);CREATE TABLE IF NOT EXISTS profiles(name TEXT PRIMARY KEY COLLATE NOCASE,json TEXT NOT NULL);")?;
        db.execute_batch("CREATE TABLE IF NOT EXISTS conversion_usage(job_key TEXT PRIMARY KEY,source TEXT NOT NULL,target TEXT NOT NULL,completed_at INTEGER NOT NULL);CREATE INDEX IF NOT EXISTS conversion_usage_time ON conversion_usage(completed_at);")?;
        Ok(Self { db: Mutex::new(db) })
    }
    pub(crate) fn db(&self) -> Result<std::sync::MutexGuard<'_, Connection>> {
        self.db
            .lock()
            .map_err(|_| Error::Usage("Profile lock".into()))
    }
    pub fn setting(&self, key: &str) -> Result<Option<String>> {
        Ok(self
            .db()?
            .query_row("SELECT value FROM settings WHERE key=?1", [key], |r| {
                r.get(0)
            })
            .optional()?)
    }
    pub fn set_setting(&self, key: &str, value: &str) -> Result<()> {
        if key.len() > 100 || value.len() > 32768 {
            return Err(Error::Limit("Setting size".into()));
        }
        self.db()?.execute("INSERT INTO settings(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",params![key,value])?;
        Ok(())
    }
    pub fn list(&self) -> Result<Vec<Profile>> {
        let db = self.db()?;
        let mut s = db.prepare("SELECT json FROM profiles ORDER BY name LIMIT 1000")?;
        let mut rows = builtins();
        for j in s.query_map([], |r| r.get::<_, String>(0))? {
            rows.push(serde_json::from_str(&j?).map_err(|e| Error::Input(e.to_string()))?);
        }
        Ok(rows)
    }
    pub fn get(&self, name: &str) -> Result<Profile> {
        if let Some(p) = builtins()
            .into_iter()
            .find(|p| p.name.eq_ignore_ascii_case(name))
        {
            return Ok(p);
        }
        let j = self
            .db()?
            .query_row("SELECT json FROM profiles WHERE name=?1", [name], |r| {
                r.get::<_, String>(0)
            })
            .optional()?
            .ok_or_else(|| Error::Usage(format!("Profile missing: {name}")))?;
        serde_json::from_str(&j).map_err(|e| Error::Input(e.to_string()))
    }
    pub fn save(&self, p: &Profile) -> Result<()> {
        self.save_mode(p, true)
    }
    pub fn create(&self, p: &Profile) -> Result<()> {
        self.save_mode(p, false)
    }
    fn save_mode(&self, p: &Profile, replace: bool) -> Result<()> {
        p.validate()?;
        if p.builtin
            || builtins()
                .iter()
                .any(|b| b.name.eq_ignore_ascii_case(&p.name))
        {
            return Err(Error::Usage(
                "Built-in profiles are read-only; save a copy".into(),
            ));
        }
        let db = self.db()?;
        let count: i64 = db.query_row("SELECT COUNT(*) FROM profiles", [], |r| r.get(0))?;
        if count >= 1000
            && db
                .query_row(
                    "SELECT 1 FROM profiles WHERE name=?1",
                    [&p.name],
                    |_| Ok(()),
                )
                .optional()?
                .is_none()
        {
            return Err(Error::Limit("1000 profiles".into()));
        }
        let changed=db.execute("INSERT INTO profiles(name,json) VALUES(?1,?2) ON CONFLICT(name) DO UPDATE SET json=excluded.json WHERE ?3",params![p.name,serde_json::to_string(p).map_err(|e|Error::Input(e.to_string()))?,replace])?;
        if changed == 0 {
            return Err(Error::Usage(
                "Profile name already exists; edit it explicitly".into(),
            ));
        }
        Ok(())
    }
    pub fn delete(&self, name: &str) -> Result<()> {
        let mut db = self.db()?;
        let tx = db.transaction()?;
        let has_rules: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='rules')",
            [],
            |r| r.get(0),
        )?;
        if has_rules {
            let mut stmt = tx.prepare("SELECT json FROM rules")?;
            for json in stmt.query_map([], |r| r.get::<_, String>(0))? {
                let rule: crate::automation::Rule =
                    serde_json::from_str(&json?).map_err(|e| Error::Input(e.to_string()))?;
                if rule.profile.eq_ignore_ascii_case(name) {
                    return Err(Error::Usage(
                        "Profile is used by a folder rule; delete the rule first".into(),
                    ));
                }
            }
        }
        tx.execute("DELETE FROM profiles WHERE name=?1", [name])?;
        tx.commit()?;
        Ok(())
    }
    pub fn export(&self) -> Result<String> {
        serde_json::to_string_pretty(
            &self
                .list()?
                .into_iter()
                .filter(|p| !p.builtin)
                .collect::<Vec<_>>(),
        )
        .map_err(|e| Error::Input(e.to_string()))
    }
    pub fn import(&self, json: &str) -> Result<usize> {
        self.import_with_policy(json, ImportPolicy::Reject, false)
    }
}
pub fn builtins() -> Vec<Profile> {
    use Format::*;
    let images = vec![Jpeg, Png, Webp, Jxl, Tiff];
    let mut rows = vec![];
    for (name, filters, to, lossless) in [
        ("Fotoğraf Arşivleme", vec![Jpeg], Jxl, true),
        ("Google Fotoğraflar · JPEG", images.clone(), Jpeg, false),
        ("Google Fotoğraflar · PNG", images.clone(), Png, true),
        ("Google Fotoğraflar · WebP", images.clone(), Webp, false),
        (
            "Belgeleri PDF Yap",
            vec![Txt, Docx, Doc, Odt, Rtf, Pptx, Xlsx, Html, Markdown],
            Pdf,
            false,
        ),
        (
            "Video Uyumluluk",
            vec![Mov, Mkv, Avi, Webm, Wmv, Flv, Mpeg, Ts],
            Mp4,
            false,
        ),
        ("Kayıpsız Ses Arşivi", vec![Wav, Aiff, Alac], Flac, true),
        ("Web Görselleri", vec![Png, Jpeg], Webp, false),
    ] {
        rows.push(Profile {
            name: name.into(),
            filters,
            to,
            options: Options {
                lossless,
                ..Default::default()
            },
            output_dir: None,
            naming: "{stem}".into(),
            conflict: Conflict::Rename,
            builtin: true,
        });
    }
    rows
}
#[derive(Serialize)]
pub struct Recommendation {
    pub target: Format,
    pub purpose: &'static str,
    pub reason: &'static str,
}
pub fn recommendations(reg: &Registry, from: Format) -> Vec<Recommendation> {
    use Format::*;
    reg.targets(from)
        .into_iter()
        .filter_map(|target| {
            let (purpose, reason) = match target {
                Jpeg => (
                    "compatibility",
                    "Broad photo compatibility; lossy, no alpha, 8-bit",
                ),
                Png => ("lossless", "Pixel lossless, alpha; often larger for photos"),
                Jxl => (
                    "archive",
                    "JPEG reconstruction or pixel lossless; limited viewer compatibility",
                ),
                Webp => (
                    "web",
                    "Browser compatibility, alpha; selectable lossy/lossless",
                ),
                Tiff => (
                    "editing",
                    "Lossless raster editing, 16-bit/alpha; larger files",
                ),
                Mp4 => (
                    "compatibility",
                    "H.264/AAC when transcoding; remux only compatible streams",
                ),
                Flac => (
                    "lossless",
                    "PCM lossless; cannot restore information lost in lossy input",
                ),
                Pdf => (
                    "compatibility",
                    "Portable pages; document layout may change",
                ),
                _ => return None,
            };
            Some(Recommendation {
                target,
                purpose,
                reason,
            })
        })
        .collect()
}
