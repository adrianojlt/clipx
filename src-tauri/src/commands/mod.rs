pub mod apps;
pub mod clipboard;
pub mod cursor;
pub mod logging;
pub mod paste;
pub mod pinned;
pub mod recording;
pub mod sessions;
pub mod settings;
pub mod transfer;
pub mod updates;
pub mod window_pin;

use crate::error::AppError;
use crate::AppState;
use rusqlite::Connection;
use std::sync::MutexGuard;
use tauri::State;

pub(crate) fn lock_db<'a>(
    state: &'a State<'_, AppState>,
) -> Result<MutexGuard<'a, Connection>, AppError> {
    state
        .db
        .lock()
        .map_err(|e| AppError::State(format!("db mutex poisoned: {e}")))
}
