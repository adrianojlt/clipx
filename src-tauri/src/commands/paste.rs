use crate::error::AppError;
use crate::AppState;
use tauri::{AppHandle, State};

/// Time for the app behind the popup to take focus back once the popup hides.
/// Keys sent before then land in ClipX, or nowhere.
#[cfg(any(windows, target_os = "macos"))]
const FOCUS_SETTLE: std::time::Duration = std::time::Duration::from_millis(100);

/// How long a paste waits for Alt (Option) to be released before giving up.
#[cfg(any(windows, target_os = "macos"))]
const ALT_RELEASE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(2);

/// Paste the clipboard into the app in front, when the `auto_paste` setting is on,
/// or when it is off and `invert` is set.
///
/// Called by the popup right after it copied a selection and hid itself. `invert`
/// is true when the pick was made with Alt (Option on macOS) held, which flips the
/// setting for that one pick. Returns at once: the keys go out from a short-lived
/// thread after the focus settles, and a failure leaves the copy in place, logged
/// rather than reported.
#[tauri::command]
pub fn paste_into_active_app(
    app: AppHandle,
    state: State<AppState>,
    invert: bool,
) -> Result<(), AppError> {
    let enabled = state
        .settings
        .lock()
        .map(|s| s.auto_paste)
        .map_err(|_| AppError::State("settings mutex poisoned".into()))?;

    if should_paste(enabled, invert) {
        schedule_paste(app);
    }

    Ok(())
}

fn should_paste(auto_paste: bool, invert: bool) -> bool {
    auto_paste != invert
}

#[cfg(any(windows, target_os = "macos"))]
fn schedule_paste(app: AppHandle) {
    std::thread::spawn(move || {
        std::thread::sleep(FOCUS_SETTLE);

        if !wait_for_alt_release() {
            log::warn!("auto paste: Alt still held, item left on the clipboard only");
            return;
        }

        // On the main thread: on macOS, enigo resolves the V key through the
        // Text Input Sources API, which must not be called from any other.
        let dispatched = app.run_on_main_thread(|| {
            if let Err(e) = send_paste_chord() {
                log::warn!("auto paste: {e}, item left on the clipboard only");
            }
        });

        if let Err(e) = dispatched {
            log::warn!("auto paste: could not reach the main thread: {e}");
        }
    });
}

/// Hold the paste chord until Alt (Option on macOS) is up. A pick made with it
/// down (Alt+Enter, Alt+click) would otherwise reach the app as Ctrl+Alt+V:
/// on Windows `SendInput` merges the synthetic keys with the keys physically
/// held. On macOS enigo sets the event flags itself, but events posted at the
/// HID level can still pick up a held modifier, which would make Cmd+V into
/// Cmd+Option+V, so it waits there too.
#[cfg(any(windows, target_os = "macos"))]
fn wait_for_alt_release() -> bool {
    let step = std::time::Duration::from_millis(10);
    let deadline = std::time::Instant::now() + ALT_RELEASE_TIMEOUT;

    while alt_held() {
        if std::time::Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(step);
    }

    true
}

#[cfg(windows)]
fn alt_held() -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_MENU};

    // The high bit of the result is set while the key is down.
    unsafe { GetAsyncKeyState(VK_MENU.0 as i32) < 0 }
}

#[cfg(target_os = "macos")]
fn alt_held() -> bool {
    #[link(name = "CoreGraphics", kind = "framework")]
    extern "C" {
        fn CGEventSourceFlagsState(state_id: i32) -> u64;
    }

    // kCGEventSourceStateHIDSystemState: the keys physically held.
    const HID_SYSTEM_STATE: i32 = 1;
    // kCGEventFlagMaskAlternate: Option.
    const FLAG_MASK_ALTERNATE: u64 = 0x0008_0000;

    unsafe { CGEventSourceFlagsState(HID_SYSTEM_STATE) & FLAG_MASK_ALTERNATE != 0 }
}

#[cfg(not(any(windows, target_os = "macos")))]
fn schedule_paste(_app: AppHandle) {
    log::warn!("auto paste: not supported on this platform, item left on the clipboard only");
}

#[cfg(any(windows, target_os = "macos"))]
fn send_paste_chord() -> Result<(), String> {
    use enigo::{Direction, Enigo, Key, Keyboard, Settings};

    #[cfg(target_os = "macos")]
    let modifier = Key::Meta;
    #[cfg(windows)]
    let modifier = Key::Control;

    // No permission prompt: without Accessibility on macOS this fails, and the
    // selection stays a plain copy.
    let settings = Settings {
        open_prompt_to_get_permissions: false,
        ..Settings::default()
    };

    let mut enigo = Enigo::new(&settings).map_err(|e| e.to_string())?;

    enigo
        .key(modifier, Direction::Press)
        .map_err(|e| e.to_string())?;
    let clicked = enigo.key(Key::Unicode('v'), Direction::Click);
    let released = enigo.key(modifier, Direction::Release);

    clicked.and(released).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::should_paste;

    #[test]
    fn alt_inverts_the_auto_paste_setting() {
        assert!(!should_paste(false, false));
        assert!(should_paste(false, true));
        assert!(should_paste(true, false));
        assert!(!should_paste(true, true));
    }
}
