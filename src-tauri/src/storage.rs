pub fn appearance_script(preferences: &convertine_core::distribution::Preferences) -> String {
    bootstrap_script(preferences, &crate::display_paths::roots())
}
fn bootstrap_script(
    preferences: &convertine_core::distribution::Preferences,
    roots: &[crate::display_paths::DisplayRoot],
) -> String {
    format!(
        "window.__CONVERTINE_APPEARANCE__={};window.__CONVERTINE_DISPLAY_ROOTS__={};",
        serde_json::json!({"theme":preferences.theme,"accent":preferences.accent}),
        serde_json::json!(roots)
    )
}
use std::path::Path;
pub fn defer_windows(config: &mut tauri::Config) -> Vec<tauri::utils::config::WindowConfig> {
    let windows = config
        .app
        .windows
        .iter()
        .filter(|window| window.create)
        .cloned()
        .collect();
    for window in &mut config.app.windows {
        window.create = false;
    }
    windows
}
pub fn create_windows<R: tauri::Runtime>(
    app: &tauri::App<R>,
    windows: &[tauri::utils::config::WindowConfig],
    data: &Path,
    preferences: &convertine_core::distribution::Preferences,
) -> tauri::Result<()> {
    for window in windows {
        // Configuration paths are resolved relative to LocalAppData. The
        // programmatic builder accepts our absolute portable/private path.
        let created = tauri::WebviewWindowBuilder::from_config(app.handle(), window)?
            .theme(Some(crate::appearance::native_theme(&preferences.theme)))
            .data_directory(data.join("webview2"))
            .initialization_script(appearance_script(preferences))
            .build()?;
        crate::appearance::prepare(&created, preferences);
    }
    Ok(())
}
pub fn paths() -> convertine_core::Result<convertine_core::distribution::AppPaths> {
    let paths = convertine_core::distribution::AppPaths::current()?;
    #[cfg(debug_assertions)]
    let paths = {
        let mut p = paths;
        if let Some(dir) = std::env::var_os("CONVERTINE_SMOKE_DATA") {
            p.data = dir.into();
        }
        p
    };
    Ok(paths)
}

#[cfg(test)]
mod tests {
    #[test]
    fn initial_windows_are_deferred_for_explicit_profile_building() {
        let mut config = tauri::Config::default();
        config
            .app
            .windows
            .push(tauri::utils::config::WindowConfig::default());
        let windows = super::defer_windows(&mut config);
        assert_eq!(windows.len(), 1);
        assert!(windows[0].create);
        assert!(config.app.windows.iter().all(|w| !w.create));
    }

    #[test]
    fn installer_embeds_webview2_bootstrapper() {
        let config: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        assert_eq!(
            config["bundle"]["windows"]["webviewInstallMode"]["type"],
            "embedBootstrapper"
        );
    }
}

#[cfg(test)]
mod appearance_tests {
    #[test]
    fn fresh_webview_bootstrap_uses_saved_appearance() {
        let p = convertine_core::distribution::Preferences {
            theme: "light".into(),
            accent: "#1F8A70".into(),
            ..Default::default()
        };
        let roots = vec![crate::display_paths::DisplayRoot {
            name: "USERPROFILE".into(),
            path: r"C:\Users\Example".into(),
        }];
        let script = super::bootstrap_script(&p, &roots);
        let (appearance, display) = script
            .split_once(";window.__CONVERTINE_DISPLAY_ROOTS__=")
            .unwrap();
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(display.trim_end_matches(';')).unwrap(),
            serde_json::json!([{"name":"USERPROFILE","path":r"C:\Users\Example"}])
        );
        let json = appearance
            .strip_prefix("window.__CONVERTINE_APPEARANCE__=")
            .unwrap();
        let value: serde_json::Value = serde_json::from_str(json).unwrap();
        assert_eq!(
            value,
            serde_json::json!({"theme":"light","accent":"#1F8A70"})
        );
    }
}
