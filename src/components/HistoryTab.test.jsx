import { describe, it, expect, beforeEach, afterEach, vi } from "vitest";
import { act } from "react";
import { createRoot } from "react-dom/client";
import HistoryTab from "./HistoryTab";

globalThis.IS_REACT_ACT_ENVIRONMENT = true;

const history = ["alpha", "beta", "gamma"].map((content, i) => ({ id: i + 1, content }));

let container;
let root;
let onCopy;

function render({ search = "", showCount = 0 } = {}) {
  act(() => {
    root.render(
      <HistoryTab
        history={history}
        historySearch={search}
        setHistorySearch={() => {}}
        historySearchRef={{ current: null }}
        currentClipboard=""
        showCount={showCount}
        pinnedSet={new Set()}
        pinnedHiddenSet={new Set()}
        sessions={[]}
        onCopy={onCopy}
        onDataChanged={() => {}}
      />
    );
  });
}

function press(key, init = {}, target = window) {
  act(() => {
    target.dispatchEvent(
      new KeyboardEvent("keydown", { key, bubbles: true, cancelable: true, ...init })
    );
  });
}

const selected = () =>
  [...container.querySelectorAll(".item.selected .text")].map((el) => el.textContent);

beforeEach(() => {
  Element.prototype.scrollIntoView = vi.fn();
  onCopy = vi.fn();
  container = document.createElement("div");
  document.body.appendChild(container);
  root = createRoot(container);
});

afterEach(() => {
  act(() => root.unmount());
  container.remove();
});

describe("HistoryTab keyboard selection", () => {
  it("starts on the first item and Enter copies it", () => {
    render();
    expect(selected()).toEqual(["alpha"]);

    press("Enter");
    expect(onCopy).toHaveBeenCalledWith("alpha", false);
  });

  it("moves with the arrows and stops at both ends", () => {
    render();

    press("ArrowUp");
    expect(selected()).toEqual(["alpha"]);

    press("ArrowDown");
    press("ArrowDown");
    press("ArrowDown");
    expect(selected()).toEqual(["gamma"]);
    expect(Element.prototype.scrollIntoView).toHaveBeenCalledWith({ block: "nearest" });

    press("ArrowUp");
    press("Enter");
    expect(onCopy).toHaveBeenCalledWith("beta", false);
  });

  it("passes Alt on Enter and on click so the paste setting is inverted", () => {
    render();

    press("Enter", { altKey: true });
    expect(onCopy).toHaveBeenLastCalledWith("alpha", true);

    act(() => {
      container
        .querySelectorAll(".item")[2]
        .dispatchEvent(new MouseEvent("click", { bubbles: true, altKey: true }));
    });
    expect(onCopy).toHaveBeenLastCalledWith("gamma", true);
  });

  it("handles the keys from the search box once, and picks among the matches", () => {
    render({ search: "a" });
    const input = container.querySelector(".search-input");

    press("ArrowDown", {}, input);
    press("Enter", {}, input);

    expect(onCopy).toHaveBeenCalledTimes(1);
    expect(onCopy).toHaveBeenCalledWith("beta", false);
  });

  it("resets to the first item on a search change and on each show", () => {
    render();
    press("ArrowDown");
    render({ search: "a" });
    expect(selected()).toEqual(["alpha"]);

    press("ArrowDown");
    render({ search: "a", showCount: 1 });
    expect(selected()).toEqual(["alpha"]);
  });
});
