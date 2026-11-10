//! Native caption colors. Failures are diagnostic-only and never reject UI settings.
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use tauri::Manager;

fn colorref(hex: &str) -> Option<u32> {
    if hex.len() != 7 || !hex.starts_with('#') || !hex[1..].bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let rgb = u32::from_str_radix(&hex[1..], 16).ok()?;
    Some((rgb & 255) << 16 | (rgb & 0xff00) | (rgb >> 16))
}
#[derive(Clone)]
struct Appearance {
    dark: bool,
    seed: String,
    caption: u32,
    text: u32,
    border: u32,
}
impl Appearance {
    fn parse(theme: &str, seed: &str, caption: &str, text: &str, border: &str) -> Option<Self> {
        let dark = match theme {
            "light" => false,
            "dark" => true,
            _ => return None,
        };
        colorref(seed)?;
        Some(Self {
            dark,
            seed: seed.to_ascii_lowercase(),
            caption: colorref(caption)?,
            text: colorref(text)?,
            border: colorref(border)?,
        })
    }
    fn attributes(&self, high_contrast: bool) -> [(u32, u32); 3] {
        if high_contrast {
            [(34, u32::MAX), (35, u32::MAX), (36, u32::MAX)]
        } else {
            [(34, self.border), (35, self.caption), (36, self.text)]
        }
    }
    fn key(&self) -> String {
        key(if self.dark { "dark" } else { "light" }, &self.seed)
    }
}
fn key(theme: &str, seed: &str) -> String {
    format!("{theme}:{}", seed.to_ascii_lowercase())
}
pub fn native_theme(theme: &str) -> tauri::Theme {
    if theme == "light" {
        tauri::Theme::Light
    } else {
        tauri::Theme::Dark
    }
}
#[derive(Default)]
struct Visibility {
    ready: HashSet<String>,
    waiting: HashMap<String, u64>,
    next_request: u64,
}
impl Visibility {
    fn token(&self, label: &str) -> Option<u64> {
        self.waiting.get(label).copied()
    }
    fn timeout(&mut self, label: &str, token: u64) -> bool {
        if self.token(label) == Some(token) {
            self.waiting.remove(label);
            true
        } else {
            false
        }
    }
    fn destroyed(&mut self, label: &str) {
        self.ready.remove(label);
        self.waiting.remove(label);
    }
    fn request(&mut self, label: &str) -> bool {
        if self.ready.contains(label) {
            true
        } else {
            if !self.waiting.contains_key(label) {
                self.next_request = self.next_request.wrapping_add(1);
                self.waiting.insert(label.into(), self.next_request);
            }
            false
        }
    }
    fn complete(&mut self, label: &str) -> bool {
        self.ready.insert(label.into());
        self.waiting.remove(label).is_some()
    }
}
#[derive(Default)]
pub struct CaptionState {
    visibility: Mutex<Visibility>,
    schemes: Mutex<HashMap<String, Appearance>>,
}
pub fn destroyed<R: tauri::Runtime>(window: &tauri::Window<R>) {
    if let Some(state) = window.app_handle().try_state::<CaptionState>()
        && let Ok(mut v) = state.visibility.lock()
    {
        v.destroyed(window.label());
    }
}
fn show<R: tauri::Runtime>(window: &tauri::WebviewWindow<R>) {
    if let Err(error) = window.show().and_then(|_| window.set_focus()) {
        tracing::warn!(%error,"Native window show unavailable");
    }
}
pub fn request_show<R: tauri::Runtime>(window: &tauri::WebviewWindow<R>) {
    let state = window.state::<CaptionState>();
    let (ready, token) = state
        .visibility
        .lock()
        .map(|mut v| {
            let ready = v.request(window.label());
            (ready, v.token(window.label()))
        })
        .unwrap_or((true, None));
    if ready {
        show(window);
        return;
    }
    let Some(token) = token else {
        show(window);
        return;
    };
    let window = window.clone();
    // A WebView/IPC failure must not leave the application permanently invisible.
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(2));
        let state = window.state::<CaptionState>();
        let pending = state
            .visibility
            .lock()
            .map(|mut v| v.timeout(window.label(), token))
            .unwrap_or(false);
        if pending {
            tracing::warn!("Caption readiness timeout; using native light/dark fallback");
            show(&window);
        }
    });
}
pub fn prepare<R: tauri::Runtime>(
    window: &tauri::WebviewWindow<R>,
    p: &convertine_core::distribution::Preferences,
) {
    if let Err(error) = window.set_theme(Some(native_theme(&p.theme))) {
        tracing::warn!(%error,"Native window theme unavailable");
    }
    let state = window.state::<CaptionState>();
    let cached = state
        .schemes
        .lock()
        .ok()
        .and_then(|cache| cache.get(&key(&p.theme, &p.accent)).cloned());
    if let Some(scheme) = cached {
        apply_colors(window, &scheme);
    }
}
#[tauri::command]
pub async fn window_appearance(
    window: tauri::WebviewWindow,
    theme: String,
    seed: String,
    caption: String,
    text: String,
    border: String,
) {
    let Some(scheme) = Appearance::parse(&theme, &seed, &caption, &text, &border) else {
        tracing::warn!("Invalid native caption scheme ignored");
        return;
    };
    if let Err(error) = window.set_theme(Some(native_theme(&theme))) {
        tracing::warn!(%error,"Native window theme unavailable");
    }
    apply_colors(&window, &scheme);
    let state = window.state::<CaptionState>();
    if let Ok(mut cache) = state.schemes.lock() {
        // Settings offers a small palette, but arbitrary valid seeds are supported.
        if cache.len() >= 32 {
            cache.clear();
        }
        cache.insert(scheme.key(), scheme);
    }
    let pending = state
        .visibility
        .lock()
        .map(|mut v| v.complete(window.label()))
        .unwrap_or(false);
    if pending {
        show(&window);
    }
}
#[cfg(windows)]
fn apply_colors<R: tauri::Runtime>(window: &tauri::WebviewWindow<R>, scheme: &Appearance) {
    use std::ffi::c_void;
    #[repr(C)]
    struct Version {
        size: u32,
        major: u32,
        minor: u32,
        build: u32,
        platform: u32,
        service_pack: [u16; 128],
    }
    #[link(name = "ntdll")]
    unsafe extern "system" {
        fn RtlGetVersion(version: *mut Version) -> i32;
    }
    #[link(name = "dwmapi")]
    unsafe extern "system" {
        fn DwmSetWindowAttribute(
            hwnd: *mut c_void,
            attribute: u32,
            value: *const c_void,
            size: u32,
        ) -> i32;
    }
    static BUILD: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    let build = *BUILD.get_or_init(|| {
        let mut v = Version {
            size: std::mem::size_of::<Version>() as u32,
            major: 0,
            minor: 0,
            build: 0,
            platform: 0,
            service_pack: [0; 128],
        };
        // SAFETY: correctly sized, writable OSVERSIONINFOW; available on supported Windows.
        if unsafe { RtlGetVersion(&mut v) } >= 0 {
            v.build
        } else {
            0
        }
    });
    if build < 22000 {
        return;
    }
    let hwnd = match window.hwnd() {
        Ok(hwnd) => hwnd,
        Err(error) => {
            tracing::warn!(%error,"Native caption handle unavailable");
            return;
        }
    };
    #[repr(C)]
    struct HighContrast {
        size: u32,
        flags: u32,
        default_scheme: *mut u16,
    }
    #[link(name = "user32")]
    unsafe extern "system" {
        fn SystemParametersInfoW(action: u32, param: u32, value: *mut c_void, flags: u32) -> i32;
    }
    let mut contrast = HighContrast {
        size: std::mem::size_of::<HighContrast>() as u32,
        flags: 0,
        default_scheme: std::ptr::null_mut(),
    };
    // SAFETY: SPI_GETHIGHCONTRAST receives a correctly sized writable HIGHCONTRASTW.
    let queried = unsafe {
        SystemParametersInfoW(
            0x0042,
            contrast.size,
            (&mut contrast as *mut HighContrast).cast(),
            0,
        )
    };
    let high_contrast = if queried == 0 {
        tracing::warn!("High contrast query unavailable; using system caption colors");
        true
    } else {
        contrast.flags & 1 != 0
    }; // HCF_HIGHCONTRASTON; checked on each apply, not cached.
    for (attribute, color) in scheme.attributes(high_contrast) {
        // SAFETY: live Tauri HWND and a valid COLORREF for the duration of the call.
        let result = unsafe {
            DwmSetWindowAttribute(
                hwnd.0 as _,
                attribute,
                (&color as *const u32).cast(),
                std::mem::size_of::<u32>() as u32,
            )
        };
        if result < 0 {
            tracing::warn!(attribute, result, "Native caption color unavailable");
        }
    }
}
#[cfg(not(windows))]
fn apply_colors<R: tauri::Runtime>(_: &tauri::WebviewWindow<R>, _: &Appearance) {}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn validates_the_whole_scheme_and_converts_rgb_to_windows_colorref() {
        assert_eq!(colorref("#1234AB"), Some(0xAB3412));
        for invalid in ["orange", "#12345", "#12345678", "#12gg34", "#ğ1234"] {
            assert!(colorref(invalid).is_none());
        }
        assert!(Appearance::parse("light", "#1F8A70", "#FFFFFF", "#101010", "#777777").is_some());
        assert!(Appearance::parse("system", "#1F8A70", "#FFFFFF", "#101010", "#777777").is_none());
        assert!(Appearance::parse("dark", "invalid", "#FFFFFF", "#101010", "#777777").is_none());
        assert!(Appearance::parse("dark", "#1F8A70", "white", "#101010", "#777777").is_none());
    }
    #[test]
    fn shows_only_requested_windows_after_the_first_scheme_is_ready() {
        let mut state = Visibility::default();
        assert!(!state.request("main"));
        assert!(state.complete("main"));
        assert!(!state.complete("quick")); // a background initialization cannot show itself
        assert!(state.request("quick"));
        assert!(!state.complete("main")); // a later color update cannot reopen a hidden window
    }
    #[test]
    fn high_contrast_restores_system_colors_and_custom_colors_return_when_disabled() {
        let scheme = Appearance::parse("dark", "#1F8A70", "#123456", "#FFFFFF", "#456789").unwrap();
        assert_eq!(
            scheme.attributes(true),
            [(34, u32::MAX), (35, u32::MAX), (36, u32::MAX)]
        );
        assert_eq!(
            scheme.attributes(false),
            [(34, 0x896745), (35, 0x563412), (36, 0xFFFFFF)]
        );
    }
    #[test]
    fn a_destroyed_label_must_wait_for_its_recreated_window_scheme() {
        let mut state = Visibility::default();
        state.complete("quick");
        assert!(state.request("quick"));
        state.destroyed("quick");
        assert!(!state.request("quick"));
        assert!(state.complete("quick"));
        state.destroyed("quick");
        assert!(!state.complete("quick"));
    }

    #[test]
    fn an_old_show_timeout_cannot_consume_a_recreated_windows_pending_show() {
        let mut state = Visibility::default();
        state.request("quick");
        let old = state.token("quick").unwrap();
        state.destroyed("quick");
        state.request("quick");
        assert!(!state.timeout("quick", old));
        assert!(state.complete("quick"));
    }
}
