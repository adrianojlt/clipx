use crate::commands::lock_db;
use crate::error::AppError;
use crate::settings::{normalize_shortcut, save_settings, Settings};
use crate::window::{clamp_to_monitor, monitor_under_point, shortcut_handler};
use crate::AppState;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut};

fn is_tab_shortcut(key: &str) -> bool {
    key.starts_with("tab_shortcut_")
}

fn apply_field(s: &mut Settings, key: &str, value: &str) -> Result<(), AppError> {
    match key {
        "history_limit" => {
            s.history_limit = value
                .parse::<u32>()
                .map_err(|_| AppError::Validation(format!("Invalid history_limit: {value}")))?;
        }
        "window_width" => {
            s.window_width = value
                .parse::<f64>()
                .map_err(|_| AppError::Validation(format!("Invalid window_width: {value}")))?;
        }
        "window_height" => {
            s.window_height = value
                .parse::<f64>()
                .map_err(|_| AppError::Validation(format!("Invalid window_height: {value}")))?;
        }
        "tab_shortcut_pinned" => s.tab_shortcut_pinned = value.to_string(),
        "tab_shortcut_history" => s.tab_shortcut_history = value.to_string(),
        "tab_shortcut_sessions" => s.tab_shortcut_sessions = value.to_string(),
        "tab_shortcut_find" => s.tab_shortcut_find = value.to_string(),
        "theme" => s.theme = value.to_string(),
        "check_updates_on_startup" => {
            s.check_updates_on_startup = value.parse::<bool>().map_err(|_| {
                AppError::Validation(format!("Invalid check_updates_on_startup: {value}"))
            })?;
        }
        "dismissed_version" => s.dismissed_version = value.to_string(),
        "auto_paste" => {
            s.auto_paste = value
                .parse::<bool>()
                .map_err(|_| AppError::Validation(format!("Invalid auto_paste: {value}")))?;
        }
        _ => return Err(AppError::Settings(format!("Unknown setting: {key}"))),
    }

    Ok(())
}

fn settings_from_state(state: &State<AppState>) -> Result<Settings, AppError> {
    state
        .settings
        .lock()
        .map(|s| s.clone())
        .map_err(|_| AppError::State("settings mutex poisoned".into()))
}

fn apply_settings_to_state(settings: &Settings, state: &State<AppState>) -> Result<(), AppError> {
    let mut s = state
        .settings
        .lock()
        .map_err(|_| AppError::State("settings mutex poisoned".into()))?;
    *s = settings.clone();
    Ok(())
}

#[tauri::command]
pub fn get_setting(key: String, state: State<AppState>) -> Result<String, AppError> {
    let settings = settings_from_state(&state)?;
    let val = serde_json::to_value(&settings)?;

    match val.get(&key) {
        Some(serde_json::Value::String(s)) => Ok(s.clone()),
        Some(v) => Ok(v.to_string()),
        None => Err(AppError::Settings(format!("Unknown setting: {key}"))),
    }
}

#[tauri::command]
pub fn set_setting(
    key: String,
    value: String,
    state: State<AppState>,
    app: AppHandle,
) -> Result<(), AppError> {
    if key == "hotkey" {
        return update_shortcut(value, state, app);
    }

    let mut settings = settings_from_state(&state)?;
    apply_field(&mut settings, &key, &value)?;

    settings.validate();
    save_settings(&app, &settings)?;
    apply_settings_to_state(&settings, &state)?;

    if is_tab_shortcut(&key) || key == "theme" {
        let _ = app.emit("settings-changed", &key);
    }

    if key == "history_limit" {
        let conn = lock_db(&state)?;

        conn.execute(
            "DELETE FROM clipboard_history WHERE id NOT IN \
             (SELECT id FROM clipboard_history ORDER BY created_at DESC LIMIT ?1)",
            [settings.history_limit as i64],
        )?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Settings;

    #[test]
    fn apply_field_invalid_history_limit() {
        let mut s = Settings::default();
        assert!(matches!(
            apply_field(&mut s, "history_limit", "abc"),
            Err(AppError::Validation(_))
        ));
    }

    #[test]
    fn apply_field_invalid_window_width() {
        let mut s = Settings::default();
        assert!(matches!(
            apply_field(&mut s, "window_width", "not_a_float"),
            Err(AppError::Validation(_))
        ));
    }

    #[test]
    fn apply_field_invalid_window_height() {
        let mut s = Settings::default();
        assert!(matches!(
            apply_field(&mut s, "window_height", "not_a_float"),
            Err(AppError::Validation(_))
        ));
    }

    #[test]
    fn apply_field_unknown_key() {
        let mut s = Settings::default();
        assert!(matches!(
            apply_field(&mut s, "bogus_key", "value"),
            Err(AppError::Settings(_))
        ));
    }

    #[test]
    fn apply_field_invalid_check_updates_on_startup() {
        let mut s = Settings::default();
        assert!(matches!(
            apply_field(&mut s, "check_updates_on_startup", "maybe"),
            Err(AppError::Validation(_))
        ));
        assert!(s.check_updates_on_startup);
    }

    #[test]
    fn apply_field_valid_update_settings() {
        let mut s = Settings::default();
        apply_field(&mut s, "check_updates_on_startup", "false").unwrap();
        assert!(!s.check_updates_on_startup);
        apply_field(&mut s, "dismissed_version", "0.1.29").unwrap();
        assert_eq!(s.dismissed_version, "0.1.29");
    }

    #[test]
    fn apply_field_auto_paste() {
        let mut s = Settings::default();
        assert!(!s.auto_paste);
        apply_field(&mut s, "auto_paste", "true").unwrap();
        assert!(s.auto_paste);
        assert!(matches!(
            apply_field(&mut s, "auto_paste", "yes"),
            Err(AppError::Validation(_))
        ));
        assert!(s.auto_paste);
    }

    // Switching the cycler off must not disturb the binding: Alt+Esc cannot be
    // recorded back, so a forgotten chord is unrecoverable from the recorder.
    #[test]
    fn disabling_the_cycler_releases_the_shortcut_but_keeps_the_binding() {
        let hotkey = "Alt+Esc";

        assert!(
            super::cycle_shortcut(hotkey, true).is_some(),
            "enabled: the chord must be claimed"
        );
        assert!(
            super::cycle_shortcut(hotkey, false).is_none(),
            "disabled: nothing may be claimed"
        );
    }

    #[test]
    fn an_unbound_cycler_claims_nothing_even_when_enabled() {
        assert!(super::cycle_shortcut("", true).is_none());
        assert!(super::cycle_shortcut("   ", true).is_none());
    }

    // The reverse chord is claimed and released with the forward one, and only
    // ever behind it: registering the user's own chord first means a refusal of
    // the derived one cannot cost them the direction they configured.
    #[test]
    fn the_cycler_claims_the_shift_variant_alongside_its_chord() {
        let claimed = super::cycle_shortcuts("Alt+Esc", true);

        assert_eq!(claimed.len(), 2, "both directions must be claimed");
        assert_eq!(claimed[0], super::cycle_shortcut("Alt+Esc", true).unwrap());
        assert_eq!(claimed[1], "ALT+SHIFT+ESC".parse().unwrap());

        assert!(
            super::cycle_shortcuts("Alt+Esc", false).is_empty(),
            "disabled: neither direction may be claimed"
        );
    }

    // Nothing to derive, so the cycler holds the one chord and reverse is
    // simply unavailable rather than colliding with the forward direction.
    #[test]
    fn a_chord_that_already_holds_shift_claims_only_itself() {
        assert_eq!(super::cycle_shortcuts("Alt+Shift+Esc", true).len(), 1);
    }

    // Spelling must not decide identity, or turning the feature off and on again
    // would fail to release what it registered.
    #[test]
    fn the_same_chord_spelled_differently_is_one_shortcut() {
        assert_eq!(
            super::cycle_shortcut("Alt+Esc", true),
            super::cycle_shortcut("Option+Escape", true)
        );
    }

    #[test]
    fn apply_field_valid_values() {
        let mut s = Settings::default();
        apply_field(&mut s, "history_limit", "42").unwrap();
        assert_eq!(s.history_limit, 42);
        apply_field(&mut s, "window_width", "500.0").unwrap();
        assert_eq!(s.window_width, 500.0);
        apply_field(&mut s, "tab_shortcut_pinned", "Command+P").unwrap();
        assert_eq!(s.tab_shortcut_pinned, "Command+P");
    }
}

fn swap_global_shortcut(app: &AppHandle, old: &str, new: &str) -> Result<(), AppError> {
    let normalized_new = normalize_shortcut(new);
    let normalized_old = normalize_shortcut(old);

    if normalized_new == normalized_old {
        return Ok(());
    }

    let new_shortcut = normalized_new
        .parse::<Shortcut>()
        .map_err(|e| AppError::Shortcut(e.to_string()))?;

    app.global_shortcut()
        .on_shortcut(new_shortcut, shortcut_handler)
        .map_err(|e| AppError::Shortcut(e.to_string()))?;

    if let Ok(old_shortcut) = normalized_old.parse::<Shortcut>() {
        if let Err(e) = app.global_shortcut().unregister(old_shortcut) {
            log::warn!(
                "swap_global_shortcut: failed to unregister '{}': {e}",
                normalized_old
            );
        }
    }

    Ok(())
}

#[tauri::command]
pub fn update_shortcut(
    shortcut: String,
    state: State<AppState>,
    app: tauri::AppHandle,
) -> Result<(), AppError> {
    let settings = {
        let mut s = state
            .settings
            .lock()
            .map_err(|e| AppError::State(format!("settings mutex poisoned: {e}")))?;

        swap_global_shortcut(&app, &s.hotkey, &shortcut)?;

        s.hotkey = shortcut;
        s.clone()
    };

    save_settings(&app, &settings)
}

#[tauri::command]
pub fn update_open_apps_shortcut(
    shortcut: String,
    state: State<AppState>,
    app: tauri::AppHandle,
) -> Result<(), AppError> {
    let settings = {
        let mut s = state
            .settings
            .lock()
            .map_err(|e| AppError::State(format!("settings mutex poisoned: {e}")))?;

        swap_global_shortcut(&app, &s.open_apps_hotkey, &shortcut)?;

        s.open_apps_hotkey = shortcut;
        s.clone()
    };

    save_settings(&app, &settings)
}

#[tauri::command]
pub fn update_active_app_windows_shortcut(
    shortcut: String,
    state: State<AppState>,
    app: tauri::AppHandle,
) -> Result<(), AppError> {
    let settings = {
        let mut s = state
            .settings
            .lock()
            .map_err(|e| AppError::State(format!("settings mutex poisoned: {e}")))?;

        swap_global_shortcut(&app, &s.active_app_windows_hotkey, &shortcut)?;

        s.active_app_windows_hotkey = shortcut;
        s.clone()
    };

    save_settings(&app, &settings)
}

/// The shortcut the cycler should be holding, or `None` when it should hold
/// none: switched off, or left without a binding.
fn cycle_shortcut(hotkey: &str, enabled: bool) -> Option<Shortcut> {
    if !enabled || hotkey.trim().is_empty() {
        return None;
    }

    normalize_shortcut(hotkey).parse::<Shortcut>().ok()
}

/// Every chord the cycler should be holding: the configured one, then the
/// derived Shift variant that cycles the other way. Forward stays first, so a
/// caller registering them in order claims the user's own chord before the
/// one ClipX inferred.
fn cycle_shortcuts(hotkey: &str, enabled: bool) -> Vec<Shortcut> {
    let Some(forward) = cycle_shortcut(hotkey, enabled) else {
        return Vec::new();
    };

    let reverse = crate::settings::reverse_hotkey(hotkey)
        .and_then(|reverse| reverse.parse::<Shortcut>().ok());

    std::iter::once(forward).chain(reverse).collect()
}

/// Apply the cycler's binding and its on/off state together.
///
/// One command for both, because they decide a single thing between them -
/// which shortcut, if any, ClipX holds - and applying them separately would
/// leave the hotkey registered or released according to whichever landed last.
#[tauri::command]
pub fn update_cycle_windows_shortcut(
    shortcut: String,
    enabled: bool,
    state: State<AppState>,
    app: tauri::AppHandle,
) -> Result<(), AppError> {
    let settings = {
        let mut s = state
            .settings
            .lock()
            .map_err(|e| AppError::State(format!("settings mutex poisoned: {e}")))?;

        // A binding that cannot be parsed is refused rather than silently
        // dropped, but only when it is actually going to be used.
        if enabled && !shortcut.trim().is_empty() {
            normalize_shortcut(&shortcut)
                .parse::<Shortcut>()
                .map_err(|e| AppError::Shortcut(format!("Failed to parse '{shortcut}': {e}")))?;
        }

        let desired = cycle_shortcuts(&shortcut, enabled);
        let current = cycle_shortcuts(&s.cycle_windows_hotkey, s.cycle_windows_enabled);

        if current != desired {
            // Claim the new ones first: if a registration is refused, the old
            // binding is still live and the settings are left untouched. What
            // both sets share is skipped, since re-registering a chord ClipX
            // already holds is itself an error.
            for (at, next) in desired.iter().enumerate() {
                if current.contains(next) {
                    continue;
                }

                let Err(e) = app.global_shortcut().on_shortcut(*next, shortcut_handler) else {
                    continue;
                };

                // The forward chord is the one the user chose, so a refusal is
                // theirs to see. The reverse chord is derived, and losing it
                // must not fail a change they did ask for.
                if at == 0 {
                    return Err(AppError::Shortcut(e.to_string()));
                }

                log::warn!("update_cycle_windows_shortcut: could not claim {next:?}: {e}");
            }

            for previous in &current {
                if desired.contains(previous) {
                    continue;
                }

                if let Err(e) = app.global_shortcut().unregister(*previous) {
                    log::warn!("update_cycle_windows_shortcut: failed to unregister: {e}");
                }
            }
        }

        s.cycle_windows_hotkey = shortcut;
        s.cycle_windows_enabled = enabled;
        s.clone()
    };

    save_settings(&app, &settings)
}

#[tauri::command]
pub fn apply_window_size(state: State<AppState>, app: AppHandle) -> Result<(), AppError> {
    let (width, height) = state
        .settings
        .lock()
        .map(|s| (s.window_width, s.window_height))
        .map_err(|_| AppError::State("settings mutex poisoned".into()))?;

    let Some(win) = app.get_webview_window("main") else {
        return Ok(());
    };

    win.set_size(tauri::Size::Logical(tauri::LogicalSize { width, height }))
        .map_err(|e| AppError::Window(e.to_string()))?;

    // If the window is currently visible, re clamp its position so the resize
    // can't push the right/bottom edge off the current monitor.
    if win.is_visible().unwrap_or(false) {
        if let Ok(pos) = win.outer_position() {
            let monitor = monitor_under_point(&win, pos.x, pos.y);
            let (x, y) = clamp_to_monitor(pos.x, pos.y, width, height, monitor.as_ref());
            if x != pos.x || y != pos.y {
                let _ =
                    win.set_position(tauri::Position::Physical(tauri::PhysicalPosition { x, y }));
            }
        }
    }

    Ok(())
}
