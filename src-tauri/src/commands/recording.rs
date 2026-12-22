use crate::error::AppError;
use crate::AppState;
use std::sync::atomic::Ordering;
use tauri::{AppHandle, Emitter, Manager, State};

pub(crate) const EVENT_RECORDING_PAUSED_CHANGED: &str = "recording-paused-changed";

/// The one place the pause changes, whichever control asked for it: the flag
/// the poll loop reads, the tray check mark, and an event for an open popup.
/// Tray and popup stay in sync only because both go through here.
pub(crate) fn apply_recording_paused(app: &AppHandle, paused: bool) {
    let state = app.state::<AppState>();

    state.recording_paused.store(paused, Ordering::SeqCst);

    if let Ok(guard) = state.pause_menu_item.lock() {
        if let Some(item) = guard.as_ref() {
            if let Err(e) = item.set_checked(paused) {
                log::warn!("failed to update pause tray item: {e}");
            }
        }
    }

    log::info!(
        "clipboard recording {}",
        if paused { "paused" } else { "resumed" }
    );

    let _ = app.emit(EVENT_RECORDING_PAUSED_CHANGED, paused);
}

#[tauri::command]
pub fn get_recording_paused(state: State<AppState>) -> Result<bool, AppError> {
    Ok(state.recording_paused.load(Ordering::SeqCst))
}

#[tauri::command]
pub fn set_recording_paused(app: AppHandle, paused: bool) -> Result<(), AppError> {
    apply_recording_paused(&app, paused);
    Ok(())
}
