<p align="center">
  <img src="./docs/assets/pinned.png" alt="ClipX screenshot" width="45%" />
</p>
<p align="center">
  <img src="./docs/assets/history.png" alt="ClipX screenshot" width="45%" />
</p>

<p align="center">
  <img src="./docs/assets/sessions.png" alt="ClipX screenshot" width="45%" />
</p>

A lightweight clipboard manager for desktop. It keeps track of text you copy so you can recall it later without redoing the work.

## What it does

- **Background presence** - Lives in your system tray / menu bar while you work.
- **Global hotkey** - Summon the history popup instantly with a keyboard shortcut (default `Option+Space` on macOS, `Ctrl+Space` on Windows and Linux), near your mouse cursor.
- **Quick dismiss** - Press Escape to hide the popup. When the search box is focused, the first Escape clears focus and a second Escape hides the popup.
- **Tray menu** - Open the app, change settings, or quit from the tray icon.
- **Configurable hotkey** - Record your own keyboard shortcut to summon the popup via Settings.
- **Pin items** - Pin frequently used entries so they stay at the top, reorder them, and give each one a custom label. Hide sensitive content with the eye toggle.
- **Sessions** - Group pinned items into named sessions and switch between them. The Pinned tab shows only the active session's items. The default "Favorites" session is permanent.
- **Search** - Filter both pinned items and clipboard history instantly with the search box. Press `Command+F` on macOS, `Alt+F` on Windows and Linux (configurable), to jump to the search box from anywhere in the popup.
- **Context menus** - Right-click a history or pinned item to pin it directly to a specific session.
- **Quick copy keys** - Press `1` through `9` to copy the Nth item in the current tab (or activate a session in the Sessions tab) without touching the mouse.
- **Keyboard picking** - Start typing right after the hotkey to search the current tab. In the Pinned and History tabs, move the highlighted item with the Up and Down arrows and press Enter to copy it. The highlight goes back to the first item each time the popup opens or the search changes.
- **Paste on demand** - Hold `Alt` (`Option` on macOS) while pressing Enter or clicking an item to paste it into the app you were in, even with auto-paste off. With auto-paste on, the same modifier copies without pasting. Pasting only happens while the popup is unpinned, and is supported on macOS and Windows.
- **App switcher** - A separate global hotkey (default `Control+Option+Esc` on macOS, `Alt+Shift+X` on Windows and Linux, configurable in Settings) opens a list of currently open apps, each with its icon. Search by name, then press Enter or `1` through `9`, or click, to focus an app.
- **Hold to switch** - Keep the app switcher hotkey held down, move the mouse over a row, and release: that app is focused straight away. Release with the cursor anywhere else and the list simply stays open.
- **Windows of the app you are in** - A third hotkey (default `Option+Shift+Z` on macOS, `Alt+Shift+Z` on Windows and Linux, configurable in Settings) opens the same list limited to the windows of the app in front, so three Visual Studio Code windows can be told apart without scrolling past everything else you have open. Search, Enter, `1` through `9` and hold-to-switch all work the same way.
- **Most-used apps first** - The app list is ordered by frecency, so apps you switch to often and recently sit at the top and stay within reach of the `1` through `9` keys. Usage counts are stored locally alongside the rest of your data.
- **Cycle an app's windows** *(Windows only)* - Takes over `Alt+Esc` to step through the windows of the app you are already in, instead of every window on the desktop the way Windows does. Nothing is shown and focus is never taken: each press just moves to the next window, and `Alt+Shift+Esc` steps back through them. Turn it off in Settings to hand `Alt+Esc` back to Windows, or record a different shortcut for it; the reverse chord follows whatever you record.
- **Configurable history size** - Choose how many entries to keep (up to 50) in Settings.
- **Tab shortcuts** - Switch between Pinned, History, and Sessions tabs with configurable keyboard shortcuts (default `Command+1` / `Command+2` / `Command+3` on macOS, `Alt+1` / `Alt+2` / `Alt+3` on Windows and Linux).
- **Resizable window** - Adjust the popup width and height in Settings.
- **Update notifications** - Checks the GitHub Releases page for a newer version and shows a title-bar badge; check manually from Settings or the tray menu. No auto-download, no clipboard data sent.
- **Local only** - All clipboard history stays on your machine.

## Download

Pre-built installers for macOS, Windows, and Linux are available on the [Releases](../../releases) page. On Windows, a portable `.zip` (`ClipX_<version>_x64-portable.zip`) is also provided: extract `ClipX.exe` anywhere and run it without installation or administrator rights (uses the system Microsoft Edge WebView2 Runtime and stores data in `%APPDATA%`).

> **macOS note:** If you see "ClipX is damaged and can't be opened", run this in Terminal after installing:
>
> ```bash
> xattr -cr /Applications/ClipX.app
> ```
>
> This removes the quarantine flag macOS adds to downloaded apps that aren't signed with an Apple Developer certificate.

> **macOS Accessibility permission:** The app switcher lists every window of every open app by reading them through the macOS Accessibility API, which requires ClipX itself to be granted Accessibility. Grant it under System Settings > Privacy & Security > Accessibility, then quit and relaunch ClipX. Without the grant, the switcher still lists the apps but shows a single row for each one, with no window titles.
>
> The grant is tied to the binary, not to the app name, so it does not carry across builds:
>
> - The development binary (`pnpm tauri:dev`) and the installed `/Applications/ClipX.app` are separate identities. Granting one does nothing for the other, which is why window lists can work in development and not in the installed app.
> - Release builds are ad-hoc signed (no Apple Developer ID), so macOS identifies them by their code hash. That hash changes with every release, which invalidates the grant on each update even though the toggle in System Settings can still look enabled.
>
> After installing a new version, remove the existing ClipX entry from the Accessibility list, add `/Applications/ClipX.app` again, and relaunch. Signing releases with an Apple Developer ID would give the app a stable identity and remove this step, and is the intended fix once a certificate is available.

## Testing

Run frontend unit tests:

```bash
pnpm test
```

Run tests in watch mode:

```bash
pnpm test:watch
```

Run Rust backend tests:

```bash
cd src-tauri && cargo test
```

## Code quality

Lint JavaScript and JSX:

```bash
pnpm lint
```

Format code with Prettier:

```bash
pnpm format
```

Check the Prettier formatting without changing files:

```bash
pnpm format:check
```

Format the Rust code:

```bash
cargo fmt --manifest-path src-tauri/Cargo.toml
```

Check the Rust formatting without changing files:

```bash
cargo fmt --manifest-path src-tauri/Cargo.toml --check
```

## Troubleshooting

If something goes wrong, check the log file for details.

**Log file location:**

- macOS: `~/Library/Application Support/com.adriano.clipx/logs/clipx.log`
- Windows: `%APPDATA%/ClipX/logs/clipx.log`
- Linux: `~/.config/ClipX/logs/clipx.log`

**What gets logged:**

- App startup and shutdown
- Database errors
- Clipboard monitor failures
- Settings load/save errors
- Shortcut registration failures

**What is NOT logged:**

- Clipboard content itself (privacy protection)
- Normal day-to-day operations

**The app switcher shows only one row per app:**

ClipX is not trusted for Accessibility. The log records it once per run:

```
[WARN] list_open_apps: ClipX is not trusted for Accessibility, so no window titles can be read and every app collapses to one row.
```

See the macOS Accessibility permission note under [Download](#download) for how to grant it and why the grant is lost on every update.

## Creating a release

See [RELEASING.md](./RELEASING.md) for the release checklist, including the mandatory step of publishing the draft release that the workflow creates.

## Running in development

```bash
pnpm tauri:dev
```

This starts the app with live reload for both the frontend and the Rust backend.

The development build runs under its own identifier, `com.adriano.clipx.dev`, so its database, settings and logs live in a separate folder and never touch the installed app's data:

- macOS: `~/Library/Application Support/com.adriano.clipx.dev`
- Windows: `%APPDATA%\com.adriano.clipx.dev`
- Linux: `~/.local/share/com.adriano.clipx.dev`

It can run alongside the installed app. Both start with the same default global shortcuts, so whichever starts second cannot register them: change the development build's shortcuts in its own Settings.

## Building for production

```bash
pnpm tauri build
```

The compiled app will be available under `src-tauri/target/release/`.

## Tech stack

- Tauri v2
- React + Vite
- SQLite (local storage)

---

Built for keeping things simple and local.
