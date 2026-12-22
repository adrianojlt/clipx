import { describe, it, expect, beforeEach, vi } from "vitest";
import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import App from "./App";

const { listeners, hide, writeText, pasteIntoActiveApp } = vi.hoisted(() => ({
  listeners: {},
  hide: vi.fn(async () => {}),
  writeText: vi.fn(async () => {}),
  pasteIntoActiveApp: vi.fn(async () => {}),
}));

vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: () => ({ hide, onFocusChanged: async () => () => {} }),
}));

vi.mock("@tauri-apps/api/event", () => ({
  listen: async (name, handler) => {
    listeners[name] = handler;
    return () => delete listeners[name];
  },
}));

vi.mock("@tauri-apps/plugin-clipboard-manager", () => ({ writeText }));

vi.mock("@tauri-apps/plugin-opener", () => ({ openUrl: vi.fn() }));

vi.mock("./services/updateService", () => ({ checkForUpdate: vi.fn() }));

vi.mock("./services/clipboardService", () => {
  // Not the defaults (1, 2, 3), so the tests also prove the settings are read.
  const settings = {
    tab_shortcut_pinned: "Alt+4",
    tab_shortcut_history: "Alt+5",
    tab_shortcut_sessions: "Alt+6",
    tab_shortcut_find: "Alt+F",
  };
  const pinned = [
    { id: 1, content: "pinned one", description: "", hidden: false },
    { id: 2, content: "pinned two", description: "", hidden: false },
  ];

  return {
    getHistory: async () => [
      { id: 1, content: "alpha" },
      { id: 2, content: "beta" },
      { id: 3, content: "gamma" },
    ],
    getPinned: async () => pinned,
    getGlobalPinned: async () => pinned,
    getSessions: async () => [{ id: 1, name: "Global", is_global: true, is_active: true }],
    getClipboard: async () => "",
    getRecordingPaused: async () => false,
    getSetting: async (key) => settings[key],
    listOpenApps: async () => ({ apps: [], icons: {} }),
    setAlwaysOnTop: async () => {},
    setSoftPin: async () => {},
    pasteIntoActiveApp,
    reorderPinned: vi.fn(),
    reorderSessions: vi.fn(),
  };
});

const searchBox = (tab) => screen.queryByPlaceholderText(`Search ${tab}...`);

// App registers its listeners behind awaits, so the show event has no handler
// yet when render returns.
async function openPopup() {
  render(<App />);
  await screen.findByText("pinned one");
  await waitFor(() => expect(listeners["main-window-shown"]).toBeDefined());
  return userEvent.setup();
}

const showWindow = () =>
  act(async () => {
    await listeners["main-window-shown"]({ payload: { mode: "clipboard", app: null } });
  });

beforeEach(() => {
  vi.clearAllMocks();
  // jsdom does not implement it, and every selected row calls it.
  Element.prototype.scrollIntoView = vi.fn();
});

describe("popup focus and scroll", () => {
  it("does not move focus on Tab, from the page or from a search box", async () => {
    const user = await openPopup();

    await user.tab();
    expect(document.activeElement).toBe(document.body);

    await user.click(searchBox("pinned"));
    await user.tab();
    expect(document.activeElement).toBe(searchBox("pinned"));

    await user.tab({ shift: true });
    expect(document.activeElement).toBe(searchBox("pinned"));
  });

  it("drops focus each time the window is shown", async () => {
    const user = await openPopup();
    await user.click(searchBox("pinned"));
    expect(document.activeElement).toBe(searchBox("pinned"));

    await showWindow();

    expect(document.activeElement).toBe(document.body);
  });

  it("returns the History list to the top each time the window is shown", async () => {
    const user = await openPopup();
    await user.click(screen.getByRole("button", { name: "History" }));
    const list = document.querySelector(".list");
    list.scrollTop = 120;
    expect(list.scrollTop).toBe(120);

    await showWindow();

    expect(document.querySelector(".list")).toBe(list);
    expect(list.scrollTop).toBe(0);
  });
});

describe("popup Esc", () => {
  it("hides the window", async () => {
    const user = await openPopup();

    await user.keyboard("{Escape}");

    expect(hide).toHaveBeenCalledTimes(1);
  });

  it.each(["pinned", "history", "sessions"])(
    "only leaves the %s search box, and hides on the next press",
    async (tab) => {
      const user = await openPopup();
      await user.click(screen.getByRole("button", { name: new RegExp(`^${tab}$`, "i") }));
      await user.click(searchBox(tab));

      await user.keyboard("{Escape}");
      expect(document.activeElement).toBe(document.body);
      expect(hide).not.toHaveBeenCalled();

      await user.keyboard("{Escape}");
      expect(hide).toHaveBeenCalledTimes(1);
    }
  );
});

describe("popup tab shortcuts", () => {
  it("switch to the tab each one is set to", async () => {
    const user = await openPopup();

    await user.keyboard("{Alt>}5{/Alt}");
    expect(searchBox("history")).not.toBeNull();

    await user.keyboard("{Alt>}6{/Alt}");
    expect(searchBox("sessions")).not.toBeNull();

    await user.keyboard("{Alt>}4{/Alt}");
    expect(searchBox("pinned")).not.toBeNull();
  });

  it("are ignored while a search box has focus", async () => {
    const user = await openPopup();
    await user.click(searchBox("pinned"));

    await user.keyboard("{Alt>}5{/Alt}");

    expect(searchBox("pinned")).not.toBeNull();
    expect(searchBox("history")).toBeNull();
  });
});

describe("popup number keys", () => {
  it("copy the matching pinned item, hide the window and paste", async () => {
    const user = await openPopup();

    await user.keyboard("2");

    await waitFor(() => expect(pasteIntoActiveApp).toHaveBeenCalledWith(false));
    expect(writeText).toHaveBeenCalledExactlyOnceWith("pinned two");
    expect(hide).toHaveBeenCalledTimes(1);
  });

  it("count within the filtered history", async () => {
    const user = await openPopup();
    await user.keyboard("{Alt>}5{/Alt}");
    await user.type(searchBox("history"), "m{Escape}");

    await user.keyboard("1");

    expect(writeText).toHaveBeenCalledExactlyOnceWith("gamma");
  });

  it("copy nothing in a search box, with a modifier or past the end of the list", async () => {
    const user = await openPopup();

    await user.keyboard("{Alt>}1{/Alt}{Control>}1{/Control}{Meta>}1{/Meta}");
    await user.keyboard("9");
    await user.type(searchBox("pinned"), "1");

    expect(searchBox("pinned").value).toBe("1");
    expect(writeText).not.toHaveBeenCalled();
  });
});
