use super::*;

pub struct StartupPreferences {
    pub preferences: Preferences,
    pub recovered: bool,
}
pub(super) fn decode(raw: Option<&str>) -> StartupPreferences {
    let parsed = raw.map(serde_json::from_str::<Preferences>).transpose();
    let failed = parsed.is_err();
    let mut p = parsed.ok().flatten().unwrap_or_default();
    let before = serde_json::to_value(&p).ok();
    let defaults = Preferences::default();
    p.jobs = p.jobs.clamp(1, crate::max_workers());
    p.cpu_percent = p.cpu_percent.clamp(10, 100);
    p.memory_mib = p.memory_mib.clamp(16, 4096);
    p.retention.days = p.retention.days.clamp(1, 3650);
    p.retention.max_terminal = p.retention.max_terminal.clamp(1, 1_000_000);
    if !["tr", "en"].contains(&p.language.as_str()) {
        p.language = defaults.language;
    }
    if !["dark", "light"].contains(&p.theme.as_str()) {
        p.theme = defaults.theme;
    }
    if p.accent.len() != 7
        || !p.accent.starts_with('#')
        || !p.accent[1..].bytes().all(|b| b.is_ascii_hexdigit())
    {
        p.accent = defaults.accent;
    }
    for path in [&mut p.temp_dir, &mut p.output_dir] {
        if path
            .as_ref()
            .is_some_and(|v| !v.is_absolute() || v.as_os_str().len() > 4096)
        {
            *path = None;
        }
    }
    if p.codec.validate().is_err() {
        p.codec = defaults.codec;
    }
    let recovered = failed || before != serde_json::to_value(&p).ok();
    StartupPreferences {
        preferences: p,
        recovered,
    }
}
impl ProfileStore {
    /// Startup recovery is deliberately separate from strict user-initiated saves.
    pub fn startup_preferences(&self) -> Result<StartupPreferences> {
        let raw = self.setting("preferences")?;
        let mut loaded = decode(raw.as_deref());
        if let Some(dir) = &loaded.preferences.temp_dir {
            let usable = std::fs::create_dir_all(dir).and_then(|_| tempfile::tempfile_in(dir));
            if usable.is_err() {
                loaded.preferences.temp_dir = None;
                loaded.recovered = true;
            }
        }
        loaded.preferences.apply_runtime()?;
        if loaded.recovered {
            if let Some(raw) = raw
                && let Err(error) = self.set_setting("preferences_backup", &raw)
            {
                tracing::warn!(%error, "could not back up invalid preferences");
            }
            self.save_preferences(&loaded.preferences)?;
            tracing::warn!("saved preferences recovered; defaults or clamped values applied");
        }
        Ok(loaded)
    }
}

#[cfg(test)]
mod language_tests {
    use super::*;
    #[test]
    fn fresh_and_recovered_preferences_use_english_but_preserve_turkish() {
        assert_eq!(decode(None).preferences.language, "en");
        assert_eq!(decode(Some(r#"{}"#)).preferences.language, "en");
        assert_eq!(
            decode(Some(r#"{"language":"invalid"}"#))
                .preferences
                .language,
            "en"
        );
        assert_eq!(
            decode(Some(r#"{"language":"tr"}"#)).preferences.language,
            "tr"
        );
    }
}
