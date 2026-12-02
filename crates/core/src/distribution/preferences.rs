mod recovery;
pub use recovery::StartupPreferences;
static SCRATCH: std::sync::RwLock<Option<PathBuf>> = std::sync::RwLock::new(None);
// 0: standalone caller (load saved policy), 1/2: applied disabled/enabled policy.
static HARDWARE_PERMISSION: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
use crate::{Conflict, Error, Options, Result, profiles::ProfileStore, queue::Retention};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub language: String,
    pub theme: String,
    pub accent: String,
    pub startup: bool,
    pub start_hidden: bool,
    pub notifications: bool,
    pub auto_update: bool,
    pub jobs: usize,
    pub cpu_percent: u8,
    pub memory_mib: u64,
    pub temp_dir: Option<PathBuf>,
    pub hardware: bool,
    pub codec: Options,
    pub output_dir: Option<PathBuf>,
    pub keep_structure: bool,
    pub conflict: Conflict,
    pub retention: Retention,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            language: "en".into(),
            theme: "dark".into(),
            accent: "#6750A4".into(),
            startup: false,
            start_hidden: false,
            notifications: false,
            auto_update: true,
            jobs: 2.min(crate::max_workers()),
            cpu_percent: 100,
            memory_mib: 1024,
            temp_dir: None,
            hardware: false,
            codec: Options::default(),
            output_dir: None,
            keep_structure: false,
            conflict: Conflict::Rename,
            retention: Retention::default(),
        }
    }
}
impl Preferences {
    pub fn effective_jobs(&self) -> usize {
        self.jobs
            .min((crate::logical_cores() * usize::from(self.cpu_percent) / 100).max(1))
    }

    pub fn validate(&self) -> Result<()> {
        if !["tr", "en"].contains(&self.language.as_str())
            || !["light", "dark"].contains(&self.theme.as_str())
            || self.accent.len() != 7
            || !self.accent.starts_with('#')
            || !self.accent[1..].bytes().all(|b| b.is_ascii_hexdigit())
            || self.jobs == 0
            || self.jobs > crate::max_workers()
            || !(10..=100).contains(&self.cpu_percent)
            || !(16..=4096).contains(&self.memory_mib)
            || !(1..=3650).contains(&self.retention.days)
            || !(1..=1000000).contains(&self.retention.max_terminal)
        {
            return Err(Error::Usage("Invalid preferences".into()));
        }
        for path in [&self.temp_dir, &self.output_dir].into_iter().flatten() {
            if !path.is_absolute() || path.as_os_str().len() > 4096 {
                return Err(Error::Usage("Settings folders must be absolute".into()));
            }
        }
        self.codec.validate()
    }
    pub fn apply_runtime(&self) -> Result<()> {
        self.validate()?;
        if let Some(p) = &self.temp_dir {
            std::fs::create_dir_all(p)?;
        }
        *SCRATCH
            .write()
            .map_err(|_| Error::Usage("Scratch lock".into()))? = self.temp_dir.clone();
        crate::limits::MEMORY_MIB.store(self.memory_mib, std::sync::atomic::Ordering::Release);
        crate::budget::CPU_PERCENT.store(
            self.cpu_percent.into(),
            std::sync::atomic::Ordering::Release,
        );
        HARDWARE_PERMISSION.store(
            if self.hardware { 2 } else { 1 },
            std::sync::atomic::Ordering::Release,
        );
        Ok(())
    }
}
pub fn hardware_allowed() -> Result<bool> {
    match HARDWARE_PERMISSION.load(std::sync::atomic::Ordering::Acquire) {
        1 => Ok(false),
        2 => Ok(true),
        _ => Ok(ProfileStore::open(&ProfileStore::default_path()?)?
            .preferences()?
            .hardware),
    }
}
impl ProfileStore {
    pub fn preferences(&self) -> Result<Preferences> {
        Ok(recovery::decode(self.setting("preferences")?.as_deref()).preferences)
    }
    pub fn save_preferences(&self, p: &Preferences) -> Result<()> {
        p.validate()?;
        self.set_setting(
            "preferences",
            &serde_json::to_string(p).map_err(|e| Error::Input(e.to_string()))?,
        )
    }
}

/// An owned, lease-marked workspace: crash recovery removes it once stale.
pub(crate) fn scratch_dir(fallback: &std::path::Path) -> Result<crate::staging::ScratchDir> {
    let configured = SCRATCH
        .read()
        .map_err(|_| Error::Usage("Scratch lock".into()))?
        .clone();
    if let Some(dir) = &configured {
        // Output folders are recovered by the queue; a custom temp folder is
        // recovered here. Only marker-owned, unlocked, stale entries are removed.
        if let Err(error) = crate::publish::clean_stale_partials(dir, &|_| Ok(false)) {
            tracing::warn!(%error, "partial recovery skipped");
        }
    }
    crate::staging::ScratchDir::new(&configured.unwrap_or_else(|| fallback.into()))
}

/// Only fields which apply immediately; unrelated runtime policy is never applied here.
#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AppearancePatch {
    pub theme: Option<String>,
    pub accent: Option<String>,
    pub jobs: Option<usize>,
    pub language: Option<String>,
}
#[derive(Serialize)]
pub struct PreferencesSaved {
    pub preferences: Preferences,
    pub warnings: Vec<String>,
}
impl PreferencesSaved {
    pub fn new(preferences: Preferences) -> Self {
        Self {
            preferences,
            warnings: Vec::new(),
        }
    }
    /// Persisted settings remain authoritative even if an OS integration is unavailable.
    pub fn follow_up(
        &mut self,
        label: &str,
        result: std::result::Result<(), impl std::fmt::Display>,
    ) {
        if let Err(error) = result {
            let warning = format!("{label}: {error}");
            tracing::warn!("{warning}");
            self.warnings.push(warning);
        }
    }
}
impl ProfileStore {
    pub fn appearance_set(&self, patch: &AppearancePatch) -> Result<Preferences> {
        use rusqlite::OptionalExtension;
        // Keep read/merge/write under one lock, including requests from another window.
        let db = self.db()?;
        let raw: Option<String> = db
            .query_row(
                "SELECT value FROM settings WHERE key='preferences'",
                [],
                |r| r.get(0),
            )
            .optional()?;
        let mut p = recovery::decode(raw.as_deref()).preferences;
        if let Some(v) = &patch.theme {
            p.theme = v.clone();
        }
        if let Some(v) = &patch.accent {
            p.accent = v.clone();
        }
        if let Some(v) = patch.jobs {
            p.jobs = v;
        }
        if let Some(v) = &patch.language {
            p.language = v.clone();
        }
        if !["tr", "en"].contains(&p.language.as_str())
            || !["light", "dark"].contains(&p.theme.as_str())
            || p.accent.len() != 7
            || !p.accent.starts_with('#')
            || !p.accent[1..].bytes().all(|b| b.is_ascii_hexdigit())
            || p.jobs == 0
            || p.jobs > crate::max_workers()
        {
            return Err(Error::Usage("Invalid preferences".into()));
        }
        let json = serde_json::to_string(&p).map_err(|e| Error::Input(e.to_string()))?;
        db.execute("INSERT INTO settings(key,value) VALUES('preferences',?1) ON CONFLICT(key) DO UPDATE SET value=excluded.value",[json])?;
        Ok(p)
    }
    pub fn save_preferences_with_warnings(
        &self,
        p: &Preferences,
        followups: impl FnOnce(&mut PreferencesSaved),
    ) -> Result<PreferencesSaved> {
        self.save_preferences(p)?;
        let mut result = PreferencesSaved::new(p.clone());
        followups(&mut result);
        Ok(result)
    }
}
