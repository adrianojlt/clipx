use crate::AppState;
use tauri::{Emitter, Manager, Monitor, PhysicalPosition, WebviewWindow};
use tauri_plugin_global_shortcut::{Shortcut, ShortcutEvent, ShortcutState};

/// What the popup is being opened as: the mode to render, and, when the app
/// list was asked for scoped to one app, the name its rows carry.
///
/// `app` is captured before the window is shown, since showing it takes focus
/// away from the app being scoped to.
#[derive(Clone, serde::Serialize)]
pub(crate) struct WindowShown {
    pub(crate) mode: &'static str,
    pub(crate) app: Option<String>,
}

/// Whether `shortcut` is the one `configured` describes. An unset or unparseable
/// setting matches nothing.
fn matches(shortcut: &Shortcut, configured: &str) -> bool {
    crate::settings::normalize_shortcut(configured)
        .parse::<Shortcut>()
        .is_ok_and(|configured| shortcut == &configured)
}

pub(crate) fn shortcut_handler(app: &tauri::AppHandle, shortcut: &Shortcut, event: ShortcutEvent) {
    log::info!("DBG handler {:?} {:?}", shortcut, event.state());

    // ignore key-up events
    if event.state() != ShortcutState::Pressed {
        return;
    }

    let state = app.state::<AppState>();

    let (
        width,
        height,
        open_apps_hotkey,
        active_app_windows_hotkey,
        cycle_windows_hotkey,
        cycle_windows_enabled,
    ) = state
        .settings
        .lock()
        .map(|s| {
            (
                s.window_width,
                s.window_height,
                s.open_apps_hotkey.clone(),
                s.active_app_windows_hotkey.clone(),
                s.cycle_windows_hotkey.clone(),
                s.cycle_windows_enabled,
            )
        })
        .unwrap_or((
            400.0,
            600.0,
            String::new(),
            String::new(),
            String::new(),
            false,
        ));

    // The window cycler shows no UI and must not take focus: it acts on whatever
    // app is in front, which the popup would displace. Handled before the window
    // is touched at all.
    //
    // Switched off the shortcut is unregistered and cannot fire, so the flag is
    // belt and braces: it keeps a failed unregister from leaving the feature
    // running after the user turned it off.
    if cycle_windows_enabled {
        if matches(shortcut, &cycle_windows_hotkey) {
            crate::commands::apps::cycle_windows(false);
            return;
        }

        // Same chord plus Shift, the usual way to cycle the other way round.
        if crate::settings::reverse_hotkey(&cycle_windows_hotkey)
            .is_some_and(|reverse| matches(shortcut, &reverse))
        {
            crate::commands::apps::cycle_windows(true);
            return;
        }
    }

    let Some(win) = app.get_webview_window("main") else {
        return;
    };

    // ignore when the window is already visible and focused
    if win.is_visible().unwrap_or(false) && win.is_focused().unwrap_or(false) {
        return;
    }

    // Decide which mode the frontend should render based on which shortcut
    // fired. The scoped listing reads the app in front here, before the popup
    // is shown and ClipX itself becomes that app.
    let shown = if matches(shortcut, &active_app_windows_hotkey) {
        WindowShown {
            mode: "apps",
            // Nothing readable in front - no window, or a platform with no
            // implementation - lists every window rather than nothing.
            app: crate::commands::apps::active_app_name(),
        }
    } else if matches(shortcut, &open_apps_hotkey) {
        WindowShown {
            mode: "apps",
            app: None,
        }
    } else {
        WindowShown {
            mode: "clipboard",
            app: None,
        }
    };

    let Ok(cursor) = app.cursor_position() else {
        log::info!("DBG no cursor");
        return;
    };
    log::info!("DBG showing at {:?}", cursor);

    let monitor = monitor_under_point(&win, cursor.x as i32, cursor.y as i32);

    let (x, y) = clamp_to_monitor(
        cursor.x as i32,
        cursor.y as i32,
        width,
        height,
        monitor.as_ref(),
    );

    // show pop up window near the mouse
    let _ = win.set_size(tauri::Size::Logical(tauri::LogicalSize { width, height }));
    let _ = win.set_position(tauri::Position::Physical(PhysicalPosition { x, y }));
    let _ = win.show();
    let _ = win.set_focus();
    let _ = app.emit("main-window-shown", shown);
}

pub(crate) fn monitor_under_point(win: &WebviewWindow, x: i32, y: i32) -> Option<Monitor> {
    win.available_monitors()
        .ok()
        .and_then(|mons| {
            mons.into_iter().find(|m| {
                let p = m.position();
                let s = m.size();
                x >= p.x && x < p.x + s.width as i32 && y >= p.y && y < p.y + s.height as i32
            })
        })
        .or_else(|| win.primary_monitor().ok().flatten())
}

pub(crate) fn clamp_to_monitor(
    mut x: i32,
    mut y: i32,
    logical_w: f64,
    logical_h: f64,
    monitor: Option<&Monitor>,
) -> (i32, i32) {
    if let Some(m) = monitor {
        let scale = m.scale_factor();
        let win_w = (logical_w * scale).round() as i32;
        let win_h = (logical_h * scale).round() as i32;
        let p = m.position();
        let s = m.size();
        x = x.min(p.x + s.width as i32 - win_w).max(p.x);
        y = y.min(p.y + s.height as i32 - win_h).max(p.y);
    }
    (x, y)
}

#[cfg(test)]
mod tests {

    use super::*;

    #[test]
    fn clamp_to_monitor_without_monitor_is_passthrough() {
        assert_eq!(clamp_to_monitor(123, 456, 400.0, 600.0, None), (123, 456));
    }
}
