use crate::commands::lock_db;
use crate::error::AppError;
use crate::{AppState, ClipboardItem};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};

#[tauri::command]
pub fn get_history(state: State<AppState>) -> Result<Vec<ClipboardItem>, AppError> {
    let limit = state
        .settings
        .lock()
        .map(|s| s.history_limit)
        .map_err(|e| AppError::State(format!("settings mutex poisoned: {e}")))?
        as i64;

    let conn = lock_db(&state)?;

    let mut stmt = conn.prepare(
        "SELECT id, content, created_at FROM clipboard_history ORDER BY created_at DESC LIMIT ?1",
    )?;

    let items = stmt
        .query_map([limit], |row| {
            Ok(ClipboardItem {
                id: row.get(0)?,
                content: row.get(1)?,
                created_at: row.get(2)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    Ok(items)
}

pub(crate) fn read_clipboard_on_main_thread(app: &AppHandle) -> Result<String, AppError> {
    let (tx, rx) = std::sync::mpsc::channel::<Result<String, String>>();
    let app_inner = app.clone();

    app.run_on_main_thread(move || {
        let _ = tx.send(app_inner.clipboard().read_text().map_err(|e| e.to_string()));
    })
    .map_err(|e| AppError::Window(format!("dispatch to main thread failed: {e}")))?;

    rx.recv_timeout(std::time::Duration::from_secs(2))
        .map_err(|_| AppError::Window("clipboard read timed out".into()))?
        .map_err(|e| AppError::Window(format!("clipboard read: {e}")))
}

#[tauri::command]
pub fn get_clipboard(app: AppHandle) -> Result<String, AppError> {
    read_clipboard_on_main_thread(&app)
}

pub(crate) fn delete_history_item_impl(
    conn: &rusqlite::Connection,
    id: i64,
) -> Result<(), AppError> {
    if id <= 0 {
        return Err(AppError::Validation("Invalid id".into()));
    }

    let n = conn.execute("DELETE FROM clipboard_history WHERE id = ?1", [id])?;

    if n == 0 {
        return Err(AppError::NotFound(id));
    }

    Ok(())
}

#[tauri::command]
pub fn delete_history_item(id: i64, state: State<AppState>) -> Result<(), AppError> {
    let conn = lock_db(&state)?;
    delete_history_item_impl(&conn, id)
}

fn count_history_impl(conn: &rusqlite::Connection) -> Result<i64, AppError> {
    Ok(conn.query_row("SELECT COUNT(*) FROM clipboard_history", [], |r| r.get(0))?)
}

// Only the history table: pinned items and sessions live in their own tables
// and are kept.
fn clear_history_impl(conn: &rusqlite::Connection) -> Result<usize, AppError> {
    Ok(conn.execute("DELETE FROM clipboard_history", [])?)
}

/// Tray "Clear History": asks for confirmation, then deletes every history row.
/// The tray handler runs on the main thread, so the dialog must use the
/// callback form rather than `blocking_show`.
pub(crate) fn confirm_clear_history(app: &AppHandle) {
    let count = {
        let state = app.state::<AppState>();
        lock_db(&state).and_then(|conn| count_history_impl(&conn))
    };

    let count = match count {
        Ok(n) => n,
        Err(e) => {
            log::error!("clear history: count failed: {e}");
            return;
        }
    };

    if count == 0 {
        app.dialog()
            .message("History is already empty.")
            .title("Clear History")
            .kind(MessageDialogKind::Info)
            .show(|_| {});
        return;
    }

    let noun = if count == 1 { "item" } else { "items" };
    let app_inner = app.clone();

    app.dialog()
        .message(format!(
            "Delete all {count} history {noun}? Pinned items and sessions are kept. This cannot be undone."
        ))
        .title("Clear History")
        .kind(MessageDialogKind::Warning)
        .buttons(MessageDialogButtons::OkCancel)
        .show(move |confirmed| {
            if !confirmed {
                return;
            }
            let state = app_inner.state::<AppState>();
            match lock_db(&state).and_then(|conn| clear_history_impl(&conn)) {
                Ok(n) => {
                    log::info!("clear history: deleted {n} items");
                    let _ = app_inner.emit(crate::monitor::EVENT_CLIPBOARD_CHANGED, ());
                }
                Err(e) => log::error!("clear history: delete failed: {e}"),
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::Connection;

    fn setup() -> Connection {
        let mut conn = Connection::open_in_memory().unwrap();
        crate::db::init_db(&mut conn).unwrap();
        conn
    }

    #[test]
    fn delete_history_item_invalid_id() {
        let conn = setup();
        assert!(matches!(
            delete_history_item_impl(&conn, 0),
            Err(AppError::Validation(_))
        ));
        assert!(matches!(
            delete_history_item_impl(&conn, -1),
            Err(AppError::Validation(_))
        ));
    }

    #[test]
    fn delete_history_item_not_found() {
        let conn = setup();
        assert!(matches!(
            delete_history_item_impl(&conn, 999),
            Err(AppError::NotFound(999))
        ));
    }

    #[test]
    fn delete_history_item_success() {
        let conn = setup();
        conn.execute(
            "INSERT INTO clipboard_history (content) VALUES ('hello')",
            [],
        )
        .unwrap();
        let id = conn.last_insert_rowid();
        assert!(delete_history_item_impl(&conn, id).is_ok());
        let count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM clipboard_history WHERE id = ?1",
                [id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(count, 0);
    }

    #[test]
    fn clear_history_keeps_pinned_and_sessions() {
        let conn = setup();
        conn.execute(
            "INSERT INTO clipboard_history (content) VALUES ('a'), ('b')",
            [],
        )
        .unwrap();
        conn.execute("INSERT INTO clipboard_pinned (content) VALUES ('p')", [])
            .unwrap();
        conn.execute("INSERT INTO sessions (name) VALUES ('s')", [])
            .unwrap();
        let count = |table: &str| -> i64 {
            conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
                .unwrap()
        };
        let sessions = count("sessions");
        assert_eq!(count_history_impl(&conn).unwrap(), 2);

        assert_eq!(clear_history_impl(&conn).unwrap(), 2);

        assert_eq!(count_history_impl(&conn).unwrap(), 0);
        assert_eq!(count("clipboard_pinned"), 1);
        assert_eq!(count("sessions"), sessions);
    }
}
