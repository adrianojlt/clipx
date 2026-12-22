use crate::error::AppError;
use std::collections::HashMap;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager};

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Settings {
    pub hotkey: String,
    pub history_limit: u32,
    pub window_width: f64,
    pub window_height: f64,
    pub tab_shortcut_pinned: String,
    pub tab_shortcut_history: String,
    pub tab_shortcut_sessions: String,
    pub tab_shortcut_find: String,
    pub open_apps_hotkey: String,
    #[serde(default = "default_active_app_windows_hotkey")]
    pub active_app_windows_hotkey: String,
    #[serde(default = "default_cycle_windows_hotkey")]
    pub cycle_windows_hotkey: String,
    #[serde(default = "default_cycle_windows_enabled")]
    pub cycle_windows_enabled: bool,
    #[serde(default = "default_theme")]
    pub theme: String,
    #[serde(default = "default_true")]
    pub check_updates_on_startup: bool,
    #[serde(default)]
    pub dismissed_version: String,
    /// Paste a History or Pinned selection into the app in front, not only copy it.
    #[serde(default)]
    pub auto_paste: bool,
}

fn default_theme() -> String {
    "dark".to_string()
}

/// The open-apps popup scoped to the app in front: the same list, showing only
/// that app's own windows.
fn default_active_app_windows_hotkey() -> String {
    if cfg!(target_os = "macos") {
        "Option+Shift+Z"
    } else {
        "Alt+Shift+Z"
    }
    .to_string()
}

/// Alt+Esc on Windows, the shortcut the window cycler replaces: the OS cycles
/// every window on the desktop, this cycles the focused app's own.
///
/// Left unset everywhere else, so nothing is registered on a platform that has
/// no implementation to run.
fn default_cycle_windows_hotkey() -> String {
    if cfg!(target_os = "windows") {
        "Alt+Esc".to_string()
    } else {
        String::new()
    }
}

/// Whether the cycler holds its hotkey.
///
/// Kept apart from the binding so switching the feature off preserves the chord.
/// Alt+Esc cannot be recorded back: while ClipX holds it `RegisterHotKey` eats
/// the keystroke before the webview sees it, and while Windows holds it the
/// press moves focus off the settings window. An unset binding would therefore
/// be a one-way door, which is what this flag exists to avoid.
fn default_cycle_windows_enabled() -> bool {
    cfg!(target_os = "windows")
}

fn default_true() -> bool {
    true
}

impl Default for Settings {
    fn default() -> Self {
        // Split on macOS versus everything else, matching IS_MAC in the frontend,
        // so Windows and Linux never default to Mac key names.
        let mac = cfg!(target_os = "macos");
        let tab_mod = if mac { "Command" } else { "Alt" };
        Self {
            hotkey: if mac { "Option+Space" } else { "Ctrl+Space" }.to_string(),
            history_limit: 20,
            window_width: 600.0,
            window_height: 700.0,
            tab_shortcut_pinned: format!("{tab_mod}+1"),
            tab_shortcut_history: format!("{tab_mod}+2"),
            tab_shortcut_sessions: format!("{tab_mod}+3"),
            tab_shortcut_find: format!("{tab_mod}+F"),
            open_apps_hotkey: if mac {
                "Control+Option+Esc"
            } else {
                "Alt+Shift+X"
            }
            .to_string(),
            active_app_windows_hotkey: default_active_app_windows_hotkey(),
            cycle_windows_hotkey: default_cycle_windows_hotkey(),
            cycle_windows_enabled: default_cycle_windows_enabled(),
            theme: default_theme(),
            check_updates_on_startup: true,
            dismissed_version: String::new(),
            auto_paste: false,
        }
    }
}

impl Settings {
    pub fn validate(&mut self) {
        self.history_limit = self.history_limit.clamp(1, 500);
        self.window_width = self.window_width.clamp(300.0, 800.0);
        self.window_height = self.window_height.clamp(400.0, 900.0);
    }

    fn from_map(map: HashMap<String, String>) -> Self {
        let mut s = Self::default();

        if let Some(v) = map.get("hotkey") {
            s.hotkey = v.clone();
        }

        if let Some(raw) = map.get("history_limit") {
            match raw.parse() {
                Ok(n) => s.history_limit = n,
                Err(_) => log::warn!(
                    "settings migration: invalid history_limit {:?}, using default",
                    raw
                ),
            }
        }

        if let Some(raw) = map.get("window_width") {
            match raw.parse() {
                Ok(n) => s.window_width = n,
                Err(_) => log::warn!(
                    "settings migration: invalid window_width {:?}, using default",
                    raw
                ),
            }
        }

        if let Some(raw) = map.get("window_height") {
            match raw.parse() {
                Ok(n) => s.window_height = n,
                Err(_) => log::warn!(
                    "settings migration: invalid window_height {:?}, using default",
                    raw
                ),
            }
        }

        if let Some(v) = map.get("tab_shortcut_pinned") {
            s.tab_shortcut_pinned = v.clone();
        }

        if let Some(v) = map.get("tab_shortcut_history") {
            s.tab_shortcut_history = v.clone();
        }

        if let Some(v) = map.get("tab_shortcut_sessions") {
            s.tab_shortcut_sessions = v.clone();
        }

        if let Some(v) = map.get("tab_shortcut_find") {
            s.tab_shortcut_find = v.clone();
        }

        if let Some(v) = map.get("open_apps_hotkey") {
            s.open_apps_hotkey = v.clone();
        }

        if let Some(v) = map.get("active_app_windows_hotkey") {
            s.active_app_windows_hotkey = v.clone();
        }

        if let Some(v) = map.get("cycle_windows_hotkey") {
            s.cycle_windows_hotkey = v.clone();
        }

        if let Some(raw) = map.get("cycle_windows_enabled") {
            match raw.parse() {
                Ok(v) => s.cycle_windows_enabled = v,
                Err(_) => log::warn!(
                    "settings migration: invalid cycle_windows_enabled {:?}, using default",
                    raw
                ),
            }
        }

        if let Some(v) = map.get("theme") {
            s.theme = v.clone();
        }
        s
    }
}

pub fn settings_path(app: &AppHandle) -> Result<PathBuf, AppError> {
    Ok(app
        .path()
        .app_data_dir()
        .map_err(|e| AppError::Path(format!("Cannot resolve app data dir: {e}")))?
        .join("settings.json"))
}

#[cfg(target_os = "windows")]
fn legacy_settings_path() -> Result<PathBuf, AppError> {
    let base = std::env::var("APPDATA")
        .map_err(|_| AppError::Settings("APPDATA env var is not set".to_string()))?;
    Ok(PathBuf::from(base)
        .join("clipboard-manager")
        .join("settings.json"))
}

#[cfg(not(target_os = "windows"))]
fn legacy_settings_path() -> Result<PathBuf, AppError> {
    let home = std::env::var("HOME")
        .map_err(|_| AppError::Settings("HOME env var is not set".to_string()))?;
    Ok(PathBuf::from(home)
        .join(".config")
        .join("clipboard-manager")
        .join("settings.json"))
}

pub fn migrate_legacy_settings(app: &AppHandle) -> Result<(), AppError> {
    let new_path = settings_path(app)?;

    if new_path.exists() {
        return Ok(());
    }

    let legacy = match legacy_settings_path() {
        Ok(p) => p,
        Err(_) => return Ok(()),
    };

    if !legacy.exists() {
        return Ok(());
    }

    if let Some(parent) = new_path.parent() {
        fs::create_dir_all(parent)?;
    }

    fs::copy(&legacy, &new_path)?;
    let renamed = legacy.with_extension("json.legacy");
    fs::rename(&legacy, &renamed)?;

    log::info!(
        "settings: migrated {} -> {} (legacy renamed to {})",
        legacy.display(),
        new_path.display(),
        renamed.display()
    );

    Ok(())
}

fn corrupt_backup_path(path: &Path) -> PathBuf {
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    path.with_extension(format!("json.corrupt-{ts}"))
}

fn read_settings_file(path: &Path) -> Settings {
    let content = match fs::read_to_string(path) {
        Ok(c) => c,
        Err(e) if e.kind() == ErrorKind::NotFound => return Settings::default(),
        Err(e) => {
            log::warn!(
                "settings: failed to read {} ({e}), using defaults",
                path.display()
            );
            return Settings::default();
        }
    };

    // Try new typed format first.
    if let Ok(mut s) = serde_json::from_str::<Settings>(&content) {
        s.validate();
        return s;
    }

    // Fall back to old string-map format (migrates existing installs).
    if let Ok(map) = serde_json::from_str::<HashMap<String, String>>(&content) {
        let mut s = Settings::from_map(map);
        s.validate();
        if let Err(e) = write_settings_file(path, &s) {
            log::warn!("settings: failed to upgrade old format: {e}");
        }
        return s;
    }

    // Truly corrupt, back up and use defaults.
    let backup = corrupt_backup_path(path);
    match fs::rename(path, &backup) {
        Ok(_) => log::warn!(
            "settings: failed to parse {}; backed up to {}, using defaults",
            path.display(),
            backup.display()
        ),
        Err(rename_err) => log::warn!(
            "settings: failed to parse {}; backup rename failed ({rename_err}), using defaults",
            path.display()
        ),
    }
    Settings::default()
}

fn write_settings_file(path: &Path, settings: &Settings) -> Result<(), AppError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let content = serde_json::to_string_pretty(settings)?;
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, content)?;
    fs::rename(&tmp, path)?;
    Ok(())
}

pub fn load_settings(app: &AppHandle) -> Settings {
    let path = match settings_path(app) {
        Ok(p) => p,
        Err(e) => {
            log::warn!("settings: cannot resolve path ({e}), using defaults");
            return Settings::default();
        }
    };
    read_settings_file(&path)
}

pub fn save_settings(app: &AppHandle, settings: &Settings) -> Result<(), AppError> {
    let path = settings_path(app)?;
    write_settings_file(&path, settings)
}

pub fn normalize_shortcut(s: &str) -> String {
    s.split('+')
        .map(|tok| match tok.trim().to_uppercase().as_str() {
            "OPTION" => "ALT".to_string(),
            "META" | "COMMAND" | "CMD" => "SUPER".to_string(),
            "CONTROL" => "CTRL".to_string(),
            other => other.to_string(),
        })
        .collect::<Vec<_>>()
        .join("+")
}

/// The chord that cycles the other way: the configured one with Shift added.
///
/// Derived rather than configured, because that is the convention users
/// already expect from every window cycler - Alt+Esc forwards, Alt+Shift+Esc
/// back - and a second recorder row for a key nobody rebinds is not worth the
/// settings surface.
///
/// `None` when there is nothing sane to derive: no binding at all, or one that
/// already holds Shift, where the reverse chord would be the forward one.
pub fn reverse_hotkey(hotkey: &str) -> Option<String> {
    let normalized = normalize_shortcut(hotkey);

    let mut parts: Vec<&str> = normalized
        .split('+')
        .filter(|tok| !tok.is_empty())
        .collect();

    // A bare key is still cycleable in reverse; nothing at all is not.
    if parts.is_empty() || parts.iter().any(|tok| *tok == "SHIFT") {
        return None;
    }

    // Before the key itself, so the chord reads in the usual modifier order.
    parts.insert(parts.len() - 1, "SHIFT");

    Some(parts.join("+"))
}

#[cfg(test)]
mod tests {

    use super::*;

    #[test]
    fn reverse_hotkey_adds_shift_before_the_key() {
        assert_eq!(reverse_hotkey("Alt+Esc").as_deref(), Some("ALT+SHIFT+ESC"));
        assert_eq!(
            reverse_hotkey("Control+Option+Esc").as_deref(),
            Some("CTRL+ALT+SHIFT+ESC")
        );
    }

    #[test]
    fn reverse_hotkey_declines_when_shift_is_taken_or_nothing_is_bound() {
        assert_eq!(reverse_hotkey("Alt+Shift+Esc"), None);
        assert_eq!(reverse_hotkey(""), None);
        assert_eq!(reverse_hotkey("   "), None);
    }

    #[test]
    fn normalize_shortcut_handles_option() {
        assert_eq!(normalize_shortcut("option+space"), "ALT+SPACE");
    }

    #[test]
    fn normalize_shortcut_maps_command_variants() {
        assert_eq!(normalize_shortcut("Cmd+K"), "SUPER+K");
        assert_eq!(normalize_shortcut("Command+K"), "SUPER+K");
        assert_eq!(normalize_shortcut("Meta+K"), "SUPER+K");
    }

    #[test]
    fn normalize_shortcut_passes_through_unknown_tokens() {
        assert_eq!(normalize_shortcut("Shift+F1"), "SHIFT+F1");
    }

    #[test]
    fn normalize_shortcut_empty_returns_empty() {
        assert_eq!(normalize_shortcut(""), "");
    }

    #[test]
    fn open_apps_hotkey_default_present_and_missing() {
        let mut present = HashMap::new();
        present.insert(
            "open_apps_hotkey".to_string(),
            "Control+Shift+A".to_string(),
        );
        assert_eq!(
            Settings::from_map(present).open_apps_hotkey,
            "Control+Shift+A"
        );

        let missing = HashMap::new();
        assert_eq!(
            Settings::from_map(missing).open_apps_hotkey,
            Settings::default().open_apps_hotkey
        );
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn default_shortcuts_on_macos() {
        let s = Settings::default();
        assert_eq!(s.hotkey, "Option+Space");
        assert_eq!(s.open_apps_hotkey, "Control+Option+Esc");
        assert_eq!(s.active_app_windows_hotkey, "Option+Shift+Z");
        assert_eq!(s.tab_shortcut_pinned, "Command+1");
        assert_eq!(s.tab_shortcut_find, "Command+F");
    }

    #[test]
    #[cfg(not(target_os = "macos"))]
    fn default_shortcuts_off_macos_use_no_mac_key_names() {
        let s = Settings::default();
        assert_eq!(s.hotkey, "Ctrl+Space");
        assert_eq!(s.open_apps_hotkey, "Alt+Shift+X");
        assert_eq!(s.active_app_windows_hotkey, "Alt+Shift+Z");
        assert_eq!(s.tab_shortcut_pinned, "Alt+1");
        assert_eq!(s.tab_shortcut_history, "Alt+2");
        assert_eq!(s.tab_shortcut_sessions, "Alt+3");
        assert_eq!(s.tab_shortcut_find, "Alt+F");
        for chord in [
            &s.hotkey,
            &s.open_apps_hotkey,
            &s.active_app_windows_hotkey,
            &s.tab_shortcut_find,
        ] {
            assert!(
                !chord.contains("Option") && !chord.contains("Command"),
                "{chord}"
            );
        }
    }

    #[test]
    fn settings_round_trip() {
        use tempfile::TempDir;

        let dir = TempDir::new().unwrap();
        let path = dir.path().join("settings.json");

        let mut original = Settings::default();
        original.hotkey = "ALT+SPACE".to_string();
        original.history_limit = 15;

        write_settings_file(&path, &original).unwrap();
        let loaded = read_settings_file(&path);

        assert_eq!(loaded.hotkey, "ALT+SPACE");
        assert_eq!(loaded.history_limit, 15);
    }

    #[test]
    fn write_settings_file_is_atomic() {
        use tempfile::TempDir;

        let dir = TempDir::new().unwrap();
        let path = dir.path().join("settings.json");
        let mut s = Settings::default();
        s.hotkey = "ALT+SPACE".to_string();

        write_settings_file(&path, &s).unwrap();
        assert!(path.exists());
        assert!(!dir.path().join("settings.json.tmp").exists());

        let loaded = read_settings_file(&path);
        assert_eq!(loaded.hotkey, "ALT+SPACE");
    }

    #[test]
    fn read_settings_file_backs_up_corrupt_content() {
        use tempfile::TempDir;

        let dir = TempDir::new().unwrap();
        let path = dir.path().join("settings.json");
        fs::write(&path, "{not valid json").unwrap();

        let loaded = read_settings_file(&path);
        assert_eq!(loaded.hotkey, Settings::default().hotkey);
        assert!(!path.exists(), "corrupt file should have been renamed");

        let backups: Vec<_> = fs::read_dir(dir.path())
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| {
                e.file_name()
                    .to_string_lossy()
                    .starts_with("settings.json.corrupt-")
            })
            .collect();
        assert_eq!(backups.len(), 1, "expected exactly one corrupt backup");
    }

    #[test]
    fn read_settings_file_migrates_old_string_map_format() {
        use tempfile::TempDir;

        let dir = TempDir::new().unwrap();
        let path = dir.path().join("settings.json");

        // Old format: all values are JSON strings
        fs::write(
            &path,
            r#"{"hotkey":"ALT+SPACE","history_limit":"15","window_width":"500","window_height":"700","tab_shortcut_pinned":"Command+1","tab_shortcut_history":"Command+2"}"#,
        )
        .unwrap();

        let loaded = read_settings_file(&path);

        assert_eq!(loaded.hotkey, "ALT+SPACE");
        assert_eq!(loaded.history_limit, 15);
        assert_eq!(loaded.window_width, 500.0);
        assert!(!path.with_extension("json.corrupt-0").exists());
    }

    #[test]
    fn read_settings_file_defaults_keys_added_after_the_file_was_written() {
        use tempfile::TempDir;

        let dir = TempDir::new().unwrap();
        let path = dir.path().join("settings.json");

        // A typed settings.json as written before check_updates_on_startup and
        // dismissed_version existed. Guards the #[serde(default)] on both: without
        // it, an existing user's file fails to parse and is silently replaced by
        // defaults, losing every setting they had.
        fs::write(
            &path,
            r#"{"hotkey":"Option+Space","history_limit":20,"window_width":600.0,"window_height":700.0,"tab_shortcut_pinned":"Command+1","tab_shortcut_history":"Command+2","tab_shortcut_sessions":"Command+3","tab_shortcut_find":"Command+F","open_apps_hotkey":"Control+Option+Esc","theme":"light"}"#,
        )
        .unwrap();

        let loaded = read_settings_file(&path);

        // New keys take their defaults.
        assert!(loaded.check_updates_on_startup);
        assert_eq!(loaded.dismissed_version, "");
        assert_eq!(
            loaded.active_app_windows_hotkey,
            default_active_app_windows_hotkey()
        );
        assert_eq!(loaded.cycle_windows_hotkey, default_cycle_windows_hotkey());
        assert_eq!(
            loaded.cycle_windows_enabled,
            default_cycle_windows_enabled()
        );
        assert!(!loaded.auto_paste);

        // Pre-existing values survive, i.e. the file parsed rather than being discarded.
        assert_eq!(loaded.theme, "light");
        assert_eq!(loaded.hotkey, "Option+Space");

        // No corrupt backup: the typed branch handled it.
        let backups = fs::read_dir(dir.path())
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().contains("corrupt"))
            .count();
        assert_eq!(backups, 0);
    }

    #[test]
    fn validate_clamps_all_fields() {
        let mut s = Settings {
            hotkey: "X".to_string(),
            history_limit: 200,
            window_width: 50.0,
            window_height: 5000.0,
            tab_shortcut_pinned: "A".to_string(),
            tab_shortcut_history: "B".to_string(),
            tab_shortcut_sessions: "D".to_string(),
            tab_shortcut_find: "C".to_string(),
            open_apps_hotkey: "F".to_string(),
            active_app_windows_hotkey: "H".to_string(),
            cycle_windows_hotkey: "G".to_string(),
            cycle_windows_enabled: true,
            theme: "dark".to_string(),
            check_updates_on_startup: true,
            dismissed_version: String::new(),
            auto_paste: false,
        };

        s.validate();
        assert_eq!(s.history_limit, 200);
        assert_eq!(s.window_width, 300.0);
        assert_eq!(s.window_height, 900.0);
    }
}
