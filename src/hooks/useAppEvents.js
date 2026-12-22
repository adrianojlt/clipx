import { useEffect } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { listen } from "@tauri-apps/api/event";
import { setSetting, logError } from "../services/clipboardService";
import { matchesShortcut } from "../utils/shortcuts";
import { useHoldToSelectApp } from "./useHoldToSelectApp";
import { applyTheme } from "../theme";
import { EVENTS } from "../constants/events";

export function useAppEvents({
  activeTab,
  setActiveTab,
  mode,
  onSetMode,
  onSetAppScope,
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
  onLoadData,
  onLoadApps,
  onLoadHistory,
  onLoadClipboard,
  onLoadTabShortcuts,
  onLoadRecordingPaused,
  onSetRecordingPaused,
  onClearSearch,
  onCopy,
  onActivateSession,
  onFocusApp,
  onWindowShown,
}) {
  const holdToSelect = useHoldToSelectApp(onFocusApp);

  useEffect(() => {
    onLoadData();
    onLoadTabShortcuts();
    onLoadRecordingPaused();

    const retryTimer = setTimeout(() => onLoadData(), 500);

    let cancelled = false;
    const unlisteners = [];

    const setupListeners = async () => {
      await onLoadClipboard();

      if (cancelled) return;

      const u1 = await listen(EVENTS.CLIPBOARD_CHANGED, async () => {
        onLoadHistory();
        await onLoadClipboard();
      });

      if (cancelled) {
        u1();
        return;
      }

      unlisteners.push(u1);

      const u2 = await listen("tauri://window-focus", async () => {
        await onLoadClipboard();
      });

      if (cancelled) {
        u2();
        return;
      }

      unlisteners.push(u2);

      const u3 = await listen("main-window-shown", async (event) => {
        const nextMode = event.payload?.mode === "apps" ? "apps" : "clipboard";

        // Set before the mode, so the list never renders unscoped for a frame.
        onSetAppScope(event.payload?.app ?? null);

        if (nextMode === "apps") {
          holdToSelect.arm();
        } else {
          holdToSelect.disarm();
        }

        // Focus survives hide/show; drop it before the apps search takes it.
        document.activeElement?.blur();

        onSetMode(nextMode);
        onClearSearch();
        onLoadData();
        const appsLoaded = onLoadApps();
        onWindowShown();

        if (nextMode === "apps") {
          setTimeout(() => appsSearchRef.current?.focus(), 0);
        }

        await appsLoaded;

        holdToSelect.markListReady();
      });

      if (cancelled) {
        u3();
        return;
      }

      unlisteners.push(u3);

      const u4 = await listen("settings-changed", async (event) => {
        if (event.payload === "theme") {
          await applyTheme();
          return;
        }

        onLoadTabShortcuts();
      });

      if (cancelled) {
        u4();
        return;
      }

      unlisteners.push(u4);

      // The tray can toggle the pause while the popup is open.
      const u5 = await listen(EVENTS.RECORDING_PAUSED_CHANGED, (event) => {
        onSetRecordingPaused(event.payload === true);
      });

      if (cancelled) {
        u5();
        return;
      }

      unlisteners.push(u5);
    };

    setupListeners();

    return () => {
      cancelled = true;
      clearTimeout(retryTimer);
      unlisteners.forEach((fn) => fn());
    };
  }, [
    onLoadData,
    onLoadApps,
    onLoadHistory,
    onLoadClipboard,
    onLoadTabShortcuts,
    onLoadRecordingPaused,
    onSetRecordingPaused,
    onClearSearch,
    onSetMode,
    onSetAppScope,
    onWindowShown,
    holdToSelect,
    appsSearchRef,
  ]);

  useEffect(() => {
    const onKey = async (e) => {
      if (e.key === "Escape") await getCurrentWindow().hide();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  // The app has its own shortcuts; Tab must not move focus like a web page.
  useEffect(() => {
    const onKey = (e) => {
      if (e.key === "Tab") e.preventDefault();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  useEffect(() => {
    const onKey = (e) => {
      if (mode !== "clipboard") return;

      const tag = e.target.tagName;

      if (tag === "INPUT" || tag === "TEXTAREA") return;

      if (matchesShortcut(e, tabShortcutPinned)) {
        e.preventDefault();
        setActiveTab("pinned");
      } else if (matchesShortcut(e, tabShortcutHistory)) {
        e.preventDefault();
        setActiveTab("history");
      } else if (matchesShortcut(e, tabShortcutSessions)) {
        e.preventDefault();
        setActiveTab("sessions");
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [mode, tabShortcutPinned, tabShortcutHistory, tabShortcutSessions, setActiveTab]);

  useEffect(() => {
    const onKey = (e) => {
      if (mode !== "clipboard") return;

      if (!matchesShortcut(e, tabShortcutFind)) return;

      e.preventDefault();

      const ref =
        activeTab === "pinned"
          ? pinnedSearchRef
          : activeTab === "sessions"
            ? sessionsSearchRef
            : historySearchRef;

      ref.current?.focus();
    };

    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [mode, tabShortcutFind, activeTab, pinnedSearchRef, historySearchRef, sessionsSearchRef]);

  // Type to search: a printable key pressed outside a text field starts a
  // search in the active tab. `1`-`9` stay quick copy keys, and a key with a
  // modifier is left to the shortcuts. The character is appended by hand rather
  // than left to the browser after the focus moves, which engines do not agree on.
  useEffect(() => {
    const onKey = (e) => {
      if (mode !== "clipboard") return;

      const tag = e.target.tagName;

      if (tag === "INPUT" || tag === "TEXTAREA") return;

      if (e.key.length !== 1 || e.key === " " || /[1-9]/.test(e.key)) return;

      if (e.metaKey || e.ctrlKey || e.altKey) return;

      const [ref, setSearch] =
        activeTab === "pinned"
          ? [pinnedSearchRef, setPinnedSearch]
          : activeTab === "sessions"
            ? [sessionsSearchRef, setSessionsSearch]
            : [historySearchRef, setHistorySearch];

      e.preventDefault();
      setSearch((s) => s + e.key);
      ref.current?.focus();
    };

    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [
    mode,
    activeTab,
    pinnedSearchRef,
    historySearchRef,
    sessionsSearchRef,
    setPinnedSearch,
    setHistorySearch,
    setSessionsSearch,
  ]);

  useEffect(() => {
    let timeout;

    const onResize = () => {
      clearTimeout(timeout);

      timeout = setTimeout(async () => {
        try {
          await setSetting("window_width", String(window.innerWidth));
          await setSetting("window_height", String(window.innerHeight));
        } catch (e) {
          await logError("warn", `Failed to save window size: ${e}`);
        }
      }, 300);
    };

    window.addEventListener("resize", onResize);
    return () => {
      window.removeEventListener("resize", onResize);
      clearTimeout(timeout);
    };
  }, []);

  useEffect(() => {
    const onKey = (e) => {
      const tag = e.target.tagName;

      if (mode !== "clipboard") return;

      if (tag === "INPUT" || tag === "TEXTAREA") return;

      const num = parseInt(e.key);

      if (num >= 1 && num <= 9 && !e.metaKey && !e.ctrlKey && !e.altKey) {
        const index = num - 1;

        if (activeTab === "sessions" && index < filteredSessions.length) {
          e.preventDefault();
          onActivateSession(filteredSessions[index].id);
          return;
        }

        const list = activeTab === "pinned" ? filteredPinned : filteredHistory;

        if (index < list.length) {
          e.preventDefault();
          onCopy(list[index].content);
        }
      }
    };

    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [
    mode,
    activeTab,
    filteredPinned,
    filteredHistory,
    filteredSessions,
    onCopy,
    onActivateSession,
  ]);

  useEffect(() => {
    const onKey = (e) => {
      if (mode !== "apps") return;

      const tag = e.target.tagName;

      // number keys only act once the search box has been blurred (via Esc)
      if (tag === "INPUT" || tag === "TEXTAREA") return;

      const num = parseInt(e.key);

      if (num >= 1 && num <= 9 && !e.metaKey && !e.ctrlKey && !e.altKey) {
        const index = num - 1;

        if (index < filteredApps.length) {
          e.preventDefault();
          onFocusApp(filteredApps[index]);
        }
      }
    };

    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [mode, filteredApps, onFocusApp]);
}
