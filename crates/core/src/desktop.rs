use crate::{Error, Result};
use std::path::PathBuf;
const MENU_LABEL: &str = "Convertine ile dönüştür";
pub fn menu_label(language: &str) -> &'static str {
    if language == "tr" {
        MENU_LABEL
    } else {
        "Convert with Convertine"
    }
}
pub fn quick_requested(args: &[String]) -> bool {
    args.iter()
        .skip(1)
        .any(|s| s == "--quick" || s.starts_with("--quick="))
}
pub fn quick_args(args: &[String]) -> Vec<PathBuf> {
    let Some(index) = args
        .iter()
        .position(|s| s == "--quick" || s.starts_with("--quick="))
    else {
        return vec![];
    };
    args.iter()
        .enumerate()
        .skip(1)
        .filter_map(|(i, s)| {
            let path = if let Some(value) = s.strip_prefix("--quick=") {
                value
            } else if i > index && !s.starts_with('-') {
                s
            } else {
                return None;
            };
            let path = PathBuf::from(path);
            path.is_absolute().then_some(path)
        })
        .collect()
}
#[derive(Debug, PartialEq, Eq)]
pub enum IdleDecision {
    Exit,
    Tray,
    Visible,
}
pub fn idle_decision(visible: usize, automations: bool, shortcut: bool) -> IdleDecision {
    idle_with_jobs(visible, automations, shortcut, 0)
}
pub fn idle_with_jobs(
    visible: usize,
    automations: bool,
    shortcut: bool,
    pending: u64,
) -> IdleDecision {
    if visible > 0 {
        IdleDecision::Visible
    } else if automations || shortcut || pending > 0 {
        IdleDecision::Tray
    } else {
        IdleDecision::Exit
    }
}
#[derive(Default)]
pub struct QuickFiles {
    pending: Vec<PathBuf>,
    seen: std::collections::BTreeSet<String>,
    error: Option<String>,
}
impl QuickFiles {
    pub fn push(&mut self, paths: Vec<PathBuf>) {
        for p in paths {
            let key = p.to_string_lossy().to_lowercase();
            if self.seen.contains(&key) {
                continue;
            }
            if self.seen.len() >= 1000 {
                self.error = Some(
                    "The 1000-file limit was exceeded; remaining files were not added.".into(),
                );
                break;
            }
            self.seen.insert(key);
            self.pending.push(p);
        }
    }
    pub fn take(&mut self) -> Vec<PathBuf> {
        std::mem::take(&mut self.pending)
    }
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}
pub fn menu_command(exe: &std::path::Path) -> Result<String> {
    if !exe.is_absolute() || exe.to_string_lossy().contains('"') {
        return Err(Error::Usage("Explorer executable path".into()));
    }
    Ok(format!("\"{}\" --quick \"%1\"", exe.display()))
}
#[cfg(windows)]
const MENU_KEY: &str = r"Software\Classes\*\shell\Convertine";
#[cfg(windows)]
pub fn menu_installed() -> Result<bool> {
    if crate::distribution::AppPaths::current()?.portable
        || std::env::var_os("CONVERTINE_DATA_DIR").is_some()
    {
        return Ok(false);
    }
    let key = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
    match key.open_subkey(MENU_KEY) {
        Ok(_) => Ok(true),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e.into()),
    }
}
trait MenuRegistry {
    fn set(&mut self, key: &str, name: &str, value: &str) -> Result<()>;
    fn remove(&mut self, key: &str) -> Result<()>;
}
fn write_menu(
    registry: &mut impl MenuRegistry,
    exe: &std::path::Path,
    enabled: bool,
    language: &str,
) -> Result<()> {
    if enabled {
        let command = menu_command(exe)?;
        registry.set("", "", menu_label(language))?;
        registry.set("", "Icon", &exe.to_string_lossy())?;
        registry.set("", "MultiSelectModel", "Player")?;
        registry.set("command", "", &command)?;
    } else {
        registry.remove("")?;
    }
    Ok(())
}
#[cfg(windows)]
struct NativeMenu(winreg::RegKey);
#[cfg(windows)]
impl MenuRegistry for NativeMenu {
    fn set(&mut self, key: &str, name: &str, value: &str) -> Result<()> {
        let (key, _) = self.0.create_subkey(key)?;
        key.set_value(name, &value)?;
        Ok(())
    }
    fn remove(&mut self, key: &str) -> Result<()> {
        match self.0.delete_subkey_all(key) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e.into()),
        }
    }
}
#[cfg(windows)]
pub fn configure_menu(enabled: bool) -> Result<()> {
    let language =
        crate::profiles::ProfileStore::open(&crate::profiles::ProfileStore::default_path()?)?
            .preferences()?
            .language;
    configure_menu_language(enabled, &language)
}
#[cfg(windows)]
fn configure_menu_language(enabled: bool, language: &str) -> Result<()> {
    if crate::distribution::AppPaths::current()?.portable
        || std::env::var_os("CONVERTINE_DATA_DIR").is_some()
    {
        return Err(Error::Unsupported(
            "Explorer menu is disabled in portable mode".into(),
        ));
    }
    let exe = crate::media::local_path(&std::env::current_exe()?)?;
    let hkcu = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
    if enabled {
        let (root, _) = hkcu.create_subkey(MENU_KEY)?;
        write_menu(&mut NativeMenu(root), &exe, true, language)?;
    } else {
        match hkcu.delete_subkey_all(MENU_KEY) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.into()),
        }
    }
    let (prefs, _) = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
        .create_subkey(r"Software\ConvertineDesktop")?;
    prefs.set_value("ExplorerEnabled", &u32::from(enabled))?;
    prefs.set_value("UILanguage", &language)?;
    Ok(())
}
#[cfg(windows)]
pub fn relabel_menu(language: &str) -> Result<()> {
    if crate::distribution::AppPaths::current()?.portable
        || std::env::var_os("CONVERTINE_DATA_DIR").is_some()
    {
        return Ok(());
    }
    if menu_installed()? {
        configure_menu_language(true, language)?;
    }
    Ok(())
}
pub fn configure_startup(enabled: bool) -> Result<()> {
    if crate::distribution::AppPaths::current()?.portable
        || std::env::var_os("CONVERTINE_DATA_DIR").is_some()
    {
        return if enabled {
            Err(Error::Unsupported("Portable startup is disabled".into()))
        } else {
            Ok(())
        };
    }
    #[cfg(windows)]
    {
        use winreg::{RegKey, enums::*};
        let run = RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(
            r"Software\Microsoft\Windows\CurrentVersion\Run",
            KEY_QUERY_VALUE | KEY_SET_VALUE,
        )?;
        if enabled {
            let exe = std::env::current_exe()?;
            run.set_value("Convertine", &format!("\"{}\" --background", exe.display()))?;
        } else if run.get_value::<String, _>("Convertine").is_ok() {
            run.delete_value("Convertine")?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[derive(Default)]
    struct MemoryMenu(std::collections::BTreeMap<(String, String), String>);
    impl MenuRegistry for MemoryMenu {
        fn set(&mut self, key: &str, name: &str, value: &str) -> Result<()> {
            self.0.insert((key.into(), name.into()), value.into());
            Ok(())
        }
        fn remove(&mut self, _: &str) -> Result<()> {
            self.0.clear();
            Ok(())
        }
    }
    #[test]
    fn registry_round_trip_uses_memory_only() {
        let mut registry = MemoryMenu::default();
        let exe = std::path::Path::new(r"C:\Convertine\convertine.exe");
        write_menu(&mut registry, exe, true, "tr").unwrap();
        assert_eq!(
            registry.0[&("command".into(), "".into())],
            menu_command(exe).unwrap()
        );
        write_menu(&mut registry, exe, true, "en").unwrap();
        assert_eq!(
            registry.0[&("".into(), "".into())],
            "Convert with Convertine"
        );
        write_menu(&mut registry, exe, false, "en").unwrap();
        assert!(registry.0.is_empty());
    }
    #[test]
    fn context_arguments_and_quoted_command() {
        assert_eq!(
            quick_args(&[
                "app".into(),
                "--remote-debugging-port=123".into(),
                "--quick".into(),
                r"C:\test.png".into()
            ])
            .len(),
            1
        );
        assert_eq!(
            quick_args(&[
                "app".into(),
                "--quick".into(),
                r"C:\Türkçe 文件.png".into(),
                "relative.png".into()
            ])
            .len(),
            1
        );
        assert!(quick_args(&["app".into(), "--other".into(), r"C:\a.png".into()]).is_empty());
        assert_eq!(
            menu_command(std::path::Path::new(
                r"C:\Program Files\Convertine\convertine.exe"
            ))
            .unwrap(),
            r#""C:\Program Files\Convertine\convertine.exe" --quick "%1""#
        );
    }
}

#[cfg(test)]
mod default_language_tests {
    #[test]
    fn explorer_defaults_to_english_for_unknown_language() {
        assert_eq!(super::menu_label(""), "Convert with Convertine");
        assert_eq!(super::menu_label("unknown"), "Convert with Convertine");
        assert_eq!(super::menu_label("tr"), "Convertine ile dönüştür");
    }
}
