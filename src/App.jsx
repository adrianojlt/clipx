import { useRef, useState, useMemo, useCallback, useEffect } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { writeText } from "@tauri-apps/plugin-clipboard-manager";
import {
  getHistory,
  getPinned,
  getGlobalPinned,
  getSessions,
  getClipboard,
  getRecordingPaused,
  setRecordingPaused as setRecordingPausedCommand,
  pasteIntoActiveApp,
  getSetting,
  setSetting,
  activateSession,
  listOpenApps,
  focusApp,
  logError,
  setAlwaysOnTop,
  setSoftPin,
} from "./services/clipboardService";
import { checkForUpdate } from "./services/updateService";
import { openUrl } from "@tauri-apps/plugin-opener";

import { useAppEvents } from "./hooks/useAppEvents";
import { IS_MAC } from "./utils/shortcuts";

const TAB_MOD = IS_MAC ? "Command" : "Alt";
const UPDATE_RECHECK_INTERVAL_MS = 6 * 60 * 60 * 1000;

const PIN_NEXT = { none: "always-on-top", "always-on-top": "soft", soft: "none" };
const PIN_LABELS = { none: "Unpinned", "always-on-top": "Always on top", soft: "Soft pin" };
const PIN_TOOLTIPS = {
  none: "Pin window",
  "always-on-top": "Always on top - click to soft pin",
  soft: "Soft pin - click to unpin",
};

import AppsTab from "./components/AppsTab";
import PinnedTab from "./components/PinnedTab";
import HistoryTab from "./components/HistoryTab";
import SessionsTab from "./components/SessionsTab";

import "./App.css";

function App() {
  const [mode, setMode] = useState("clipboard");
  // The app whose windows the list is limited to, or null for every window.
  // Set by the shortcut that opens the list scoped to the app in front.
  const [appScope, setAppScope] = useState(null);
  const [activeTab, setActiveTab] = useState("pinned");
  // pinMode: 'none' | 'always-on-top' | 'soft'. Ephemeral, resets on restart.
  const [pinMode, setPinMode] = useState("none");
  const [showPinLabel, setShowPinLabel] = useState(false);
  // Mirrors the backend flag, which the tray can also change.
  const [recordingPaused, setRecordingPaused] = useState(false);
  const [update, setUpdate] = useState(null);
  // Bumped on every window show. The window is hidden, never unmounted, so the
  // lists keep their scroll offset; this drives the reset effect below.
  const [showCount, setShowCount] = useState(0);
  const pinLabelTimer = useRef(null);
  const pinChangeAtRef = useRef(0);
  const [history, setHistory] = useState([]);
  const [pinned, setPinned] = useState([]);
  const [globalPinned, setGlobalPinned] = useState([]);
  const [sessions, setSessions] = useState([]);
  const [apps, setApps] = useState([]);
  const [appIcons, setAppIcons] = useState({});
  const [currentClipboard, setCurrentClipboard] = useState("");
  const [historySearch, setHistorySearch] = useState("");
  const [pinnedSearch, setPinnedSearch] = useState("");
  const [sessionsSearch, setSessionsSearch] = useState("");
  const [appsSearch, setAppsSearch] = useState("");
  const [tabShortcutPinned, setTabShortcutPinned] = useState(`${TAB_MOD}+1`);
  const [tabShortcutHistory, setTabShortcutHistory] = useState(`${TAB_MOD}+2`);
  const [tabShortcutSessions, setTabShortcutSessions] = useState(`${TAB_MOD}+3`);
  const [tabShortcutFind, setTabShortcutFind] = useState(`${TAB_MOD}+F`);
  const pinnedSearchRef = useRef(null);
  const historySearchRef = useRef(null);
  const sessionsSearchRef = useRef(null);
  const appsSearchRef = useRef(null);

  const filteredHistory = useMemo(
    () =>
      history.filter((item) => item.content.toLowerCase().includes(historySearch.toLowerCase())),
    [history, historySearch]
  );

  const filteredPinned = useMemo(
    () =>
      pinned.filter(
        (item) =>
          item.content.toLowerCase().includes(pinnedSearch.toLowerCase()) ||
          item.description.toLowerCase().includes(pinnedSearch.toLowerCase())
      ),
    [pinned, pinnedSearch]
  );

  const filteredSessions = useMemo(
    () => sessions.filter((s) => s.name.toLowerCase().includes(sessionsSearch.toLowerCase())),
    [sessions, sessionsSearch]
  );

  const filteredApps = useMemo(() => {
    const tokens = appsSearch.toLowerCase().split(/\s+/).filter(Boolean);
    return apps.filter((a) => {
      if (appScope && a.app !== appScope) return false;
      const name = a.name.toLowerCase();
      return tokens.every((t) => name.includes(t));
    });
  }, [apps, appsSearch, appScope]);

  const pinnedSet = useMemo(() => new Set(globalPinned.map((p) => p.content)), [globalPinned]);

  const pinnedHiddenSet = useMemo(
    () => new Set(globalPinned.filter((p) => p.hidden).map((p) => p.content)),
    [globalPinned]
  );

  const loadingRef = useRef(false);
  const loadData = useCallback(async () => {
    if (loadingRef.current) return;
    loadingRef.current = true;
    try {
      const [h, p, gp, s] = await Promise.all([
        getHistory(),
        getPinned(),
        getGlobalPinned(),
        getSessions(),
      ]);
      setHistory(h);
      setPinned(p);
      setGlobalPinned(gp);
      setSessions(s);
    } catch (e) {
      console.error("Failed to load data", e);
      await logError("error", `Failed to load data: ${e}`);
    } finally {
      loadingRef.current = false;
    }
  }, []);

  const loadHistory = useCallback(async () => {
    try {
      const h = await getHistory();
      setHistory(h);
    } catch (e) {
      await logError("error", `Failed to load history: ${e}`);
    }
  }, []);

  const loadClipboard = useCallback(async () => {
    try {
      const text = await getClipboard();
      setCurrentClipboard(text);
    } catch (e) {
      await logError("warn", `Failed to load clipboard: ${e}`);
    }
  }, []);

  const loadTabShortcuts = useCallback(async () => {
    try {
      const [pinned, history, sessions, find] = await Promise.all([
        getSetting("tab_shortcut_pinned"),
        getSetting("tab_shortcut_history"),
        getSetting("tab_shortcut_sessions"),
        getSetting("tab_shortcut_find"),
      ]);
      setTabShortcutPinned(pinned);
      setTabShortcutHistory(history);
      setTabShortcutSessions(sessions);
      setTabShortcutFind(find);
    } catch (e) {
      await logError("warn", `Failed to load tab shortcuts: ${e}`);
    }
  }, []);

  const loadRecordingPaused = useCallback(async () => {
    try {
      setRecordingPaused(await getRecordingPaused());
    } catch (e) {
      await logError("warn", `Failed to load recording state: ${e}`);
    }
  }, []);

  const toggleRecordingPaused = useCallback(async () => {
    try {
      await setRecordingPausedCommand(!recordingPaused);
      setRecordingPaused(!recordingPaused);
    } catch (e) {
      await logError("error", `Failed to toggle recording: ${e}`);
    }
  }, [recordingPaused]);

  const loadApps = useCallback(async () => {
    try {
      const { apps: a, icons } = await listOpenApps();
      setApps(a);
      setAppIcons(icons);
    } catch (e) {
      await logError("error", `Failed to load apps: ${e}`);
    }
  }, []);

  const clearSearch = useCallback(() => {
    setHistorySearch("");
    setPinnedSearch("");
    setSessionsSearch("");
    setAppsSearch("");
  }, []);

  // `invertPaste` is true for a pick made with Alt (Option on macOS) held: it
  // flips the auto_paste setting for this pick, decided in the backend.
  const handleCopy = useCallback(
    async (text, invertPaste = false) => {
      await writeText(text);
      // Keep the window open when pinned; only auto-hide in the unpinned popup mode.
      // Pasting is tied to the hide: in a pinned mode ClipX keeps focus, and the
      // paste would land in ClipX itself.
      if (pinMode === "none") {
        await getCurrentWindow().hide();
        await pasteIntoActiveApp(invertPaste);
      }
    },
    [pinMode]
  );

  // Takes the row rather than its fields: `id` raises the window, `app` is the
  // process name the backend records the switch under. The hold-and-release
  // gesture supplies the same pair read back off the row's data attributes.
  const handleSelectApp = useCallback(async ({ id, app }) => {
    try {
      // Hide first. Raising a specific window still costs an AppleScript round
      // trip, and leaving the popup on screen for it is what reads as lag.
      await getCurrentWindow().hide();
      await focusApp(id, app);
    } catch (e) {
      await logError("error", `Failed to focus app: ${e}`);
    }
  }, []);

  // Cycle none -> always-on-top -> soft -> none and flash the status label.
  const cyclePinMode = useCallback(() => {
    pinChangeAtRef.current = Date.now();
    setPinMode((prev) => PIN_NEXT[prev]);
    setShowPinLabel(true);
    if (pinLabelTimer.current) clearTimeout(pinLabelTimer.current);
    pinLabelTimer.current = setTimeout(() => setShowPinLabel(false), 1500);
  }, []);

  useEffect(
    () => () => {
      if (pinLabelTimer.current) clearTimeout(pinLabelTimer.current);
    },
    []
  );

  // Update check. Stays silent in the UI whatever happens: a clipboard manager
  // must not interrupt the user because a version lookup failed.
  //
  // ClipX hides on close and single-instance re-shows the same process rather
  // than starting a new one, so a mount-only check would only ever run the
  // very first time the process launches. Re-running it on every window show
  // (throttled) is what makes "start the app" behave like a fresh check for a
  // process that's been sitting in the tray for hours or days.
  const lastCheckedAtRef = useRef(0);

  const checkForUpdates = useCallback(async ({ force = false } = {}) => {
    if (!force && Date.now() - lastCheckedAtRef.current < UPDATE_RECHECK_INTERVAL_MS) return;

    lastCheckedAtRef.current = Date.now();

    try {
      if ((await getSetting("check_updates_on_startup")) !== "true") return;

      const info = await checkForUpdate();

      if (!info) return;
      if (info.version === (await getSetting("dismissed_version"))) return;

      setUpdate(info);
    } catch (e) {
      await logError("warn", `Update check failed: ${e}`);
    }
  }, []);

  useEffect(() => {
    checkForUpdates({ force: true });
  }, [checkForUpdates]);

  const handleWindowShown = useCallback(() => {
    checkForUpdates();
    setShowCount((n) => n + 1);
  }, [checkForUpdates]);

  // Each show starts the mounted list at the top. The effect runs after the
  // tab has rendered, so it targets whichever list is now on screen.
  useEffect(() => {
    const list = document.querySelector(".list");
    if (list) list.scrollTop = 0;
  }, [showCount]);

  const dismissUpdate = useCallback(async () => {
    const version = update?.version;

    setUpdate(null);

    try {
      if (version) await setSetting("dismissed_version", version);
    } catch (e) {
      await logError("warn", `Failed to persist dismissed version: ${e}`);
    }
  }, [update]);

  useEffect(() => {
    loadApps();
  }, [loadApps]);

  const handleActivateSession = useCallback(
    async (id) => {
      try {
        await activateSession(id);
        await loadData();
      } catch (e) {
        await logError("error", `Failed to activate session: ${e}`);
      }
    },
    [loadData]
  );

  useAppEvents({
    activeTab,
    setActiveTab,
    mode,
    onSetMode: setMode,
    onSetAppScope: setAppScope,
    tabShortcutPinned,
    tabShortcutHistory,
    tabShortcutSessions,
    tabShortcutFind,
    setPinnedSearch,
    setHistorySearch,
    setSessionsSearch,
    filteredApps,
    filteredPinned,
    filteredHistory,
    filteredSessions,
    pinnedSearchRef,
    historySearchRef,
    sessionsSearchRef,
    appsSearchRef,
    onLoadData: loadData,
    onLoadApps: loadApps,
    onLoadHistory: loadHistory,
    onLoadClipboard: loadClipboard,
    onLoadTabShortcuts: loadTabShortcuts,
    onLoadRecordingPaused: loadRecordingPaused,
    onSetRecordingPaused: setRecordingPaused,
    onClearSearch: clearSearch,
    onCopy: handleCopy,
    onActivateSession: handleActivateSession,
    onWindowShown: handleWindowShown,
    onFocusApp: handleSelectApp,
  });

  // Apply the backend window toggles whenever the pin mode changes. Each branch
  // sets both commands explicitly so the prior mode is always cleared first.
  useEffect(() => {
    const applyPinMode = async () => {
      try {
        if (pinMode === "always-on-top") {
          // Regular activation policy (set_soft_pin) puts ClipX in the app
          // switcher with its icon; set_always_on_top makes it float above all.
          await setSoftPin(true);
          await setAlwaysOnTop(true);
        } else if (pinMode === "soft") {
          await setAlwaysOnTop(false);
          await setSoftPin(true);
        } else {
          await setAlwaysOnTop(false);
          await setSoftPin(false);
        }
      } catch (e) {
        await logError("error", `Failed to apply pin mode: ${e}`);
      }
    };
    applyPinMode();
  }, [pinMode]);

  // Hide the window on focus loss only when unpinned. Pinned modes stay visible.
  // The 50ms debounce absorbs the brief focus-flicker that Windows/WebView2 emits
  // when clicking UI elements in a frameless window before the click event fires.
  // The pin-change guard ignores the self-induced blur that macOS emits when
  // unpinning flips the activation policy back to Accessory, so toggling to
  // unpinned keeps the window open (matching Windows) instead of auto-hiding.
  useEffect(() => {
    const win = getCurrentWindow();
    let timer = null;
    const unlistenPromise = win.onFocusChanged(({ payload: focused }) => {
      if (!focused && pinMode === "none" && Date.now() - pinChangeAtRef.current > 700) {
        timer = setTimeout(() => win.hide(), 50);
      } else if (timer !== null) {
        clearTimeout(timer);
        timer = null;
      }
    });
    return () => {
      if (timer !== null) clearTimeout(timer);
      unlistenPromise.then((unlisten) => unlisten());
    };
  }, [pinMode]);

  return (
    <main className="container">
      <div className="title-bar" data-tauri-drag-region>
        <button
          type="button"
          className={`pin-btn pin-btn--${pinMode}`}
          title={PIN_TOOLTIPS[pinMode]}
          onMouseDown={(e) => e.stopPropagation()}
          onClick={cyclePinMode}
        >
          <svg
            className="pin-icon"
            viewBox="0 0 24 24"
            width="16"
            height="16"
            fill="none"
            stroke="currentColor"
            strokeWidth="2"
            strokeLinecap="round"
            strokeLinejoin="round"
          >
            <path d="M12 17v5" />
            <path d="M9 10.76a2 2 0 0 1-1.11 1.79l-1.78.9A2 2 0 0 0 5 15.24V16a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1v-.76a2 2 0 0 0-1.11-1.79l-1.78-.9A2 2 0 0 1 15 10.76V7a1 1 0 0 1 1-1 2 2 0 0 0 0-4H8a2 2 0 0 0 0 4 1 1 0 0 1 1 1z" />
          </svg>
          {pinMode === "soft" && <span className="pin-indicator" />}
        </button>
        <button
          type="button"
          className={`pause-btn ${recordingPaused ? "pause-btn--paused" : ""}`}
          title={recordingPaused ? "Recording paused - click to resume" : "Pause recording"}
          aria-pressed={recordingPaused}
          onMouseDown={(e) => e.stopPropagation()}
          onClick={toggleRecordingPaused}
        >
          <svg
            className="pause-icon"
            viewBox="0 0 24 24"
            width="16"
            height="16"
            fill="none"
            stroke="currentColor"
            strokeWidth="2"
            strokeLinecap="round"
            strokeLinejoin="round"
          >
            {recordingPaused ? (
              <path d="M7 4.5v15a1 1 0 0 0 1.5.86l12-7.5a1 1 0 0 0 0-1.72l-12-7.5A1 1 0 0 0 7 4.5z" />
            ) : (
              <>
                <rect x="6" y="4" width="4" height="16" rx="1" />
                <rect x="14" y="4" width="4" height="16" rx="1" />
              </>
            )}
          </svg>
        </button>
        <span className={`pin-label ${showPinLabel ? "pin-label--visible" : ""}`}>
          {PIN_LABELS[pinMode]}
        </span>
        {/* Same spot as the pin label, so it steps aside while that one flashes. */}
        <span
          className={`recording-paused-label ${recordingPaused && !showPinLabel ? "recording-paused-label--visible" : ""}`}
        >
          Recording paused
        </span>
        <img src="/icon.png" alt="ClipX" className="app-icon" />
        <h1>ClipX</h1>
        {update && (
          <span className="update-badge" onMouseDown={(e) => e.stopPropagation()}>
            <span className="update-badge-version">v{update.version}</span>
            <button
              type="button"
              className="update-badge-action"
              onClick={async () => await openUrl(update.url)}
            >
              Download
            </button>
            <button
              type="button"
              className="update-badge-dismiss"
              title="Dismiss"
              aria-label="Dismiss update notification"
              onClick={dismissUpdate}
            >
              ×
            </button>
          </span>
        )}
      </div>
      {mode === "apps" && (
        <AppsTab
          filteredApps={filteredApps}
          appIcons={appIcons}
          appsSearch={appsSearch}
          setAppsSearch={setAppsSearch}
          appsSearchRef={appsSearchRef}
          onSelect={handleSelectApp}
        />
      )}
      {mode === "clipboard" && (
        <>
          <div className="tabs">
            <button
              className={activeTab === "pinned" ? "active" : ""}
              onClick={() => setActiveTab("pinned")}
            >
              Pinned
            </button>
            <button
              className={activeTab === "history" ? "active" : ""}
              onClick={() => setActiveTab("history")}
            >
              History
            </button>
            <button
              className={activeTab === "sessions" ? "active" : ""}
              onClick={() => setActiveTab("sessions")}
            >
              Sessions
            </button>
          </div>
          {activeTab === "pinned" && (
            <PinnedTab
              pinned={pinned}
              pinnedSearch={pinnedSearch}
              setPinnedSearch={setPinnedSearch}
              pinnedSearchRef={pinnedSearchRef}
              currentClipboard={currentClipboard}
              showCount={showCount}
              sessions={sessions}
              onCopy={handleCopy}
              onDataChanged={loadData}
            />
          )}
          {activeTab === "history" && (
            <HistoryTab
              history={history}
              historySearch={historySearch}
              setHistorySearch={setHistorySearch}
              historySearchRef={historySearchRef}
              currentClipboard={currentClipboard}
              showCount={showCount}
              pinnedSet={pinnedSet}
              pinnedHiddenSet={pinnedHiddenSet}
              sessions={sessions}
              onCopy={handleCopy}
              onDataChanged={loadData}
            />
          )}
          {activeTab === "sessions" && (
            <SessionsTab
              sessions={sessions}
              sessionsSearch={sessionsSearch}
              setSessionsSearch={setSessionsSearch}
              sessionsSearchRef={sessionsSearchRef}
              onDataChanged={loadData}
            />
          )}
        </>
      )}
    </main>
  );
}

export default App;
