import { useState, useEffect, useRef } from "react";

// Keyboard selection over the list a tab renders: Up/Down move it, stopping at
// the ends, and Enter picks the selected item. Alt (Option on macOS) with Enter
// is passed to onPick, which inverts the auto-paste setting for that pick.
//
// The selection goes back to the first item on every show and every search
// change. A search that was already empty does not change on show, so the
// show count is a reset signal of its own.
//
// Keys reach it two ways: from the tab's search box, whose onKeyDown calls the
// returned handler, and from the window while no text field has focus. The
// window listener skips text fields so a key is never handled twice, and so
// the pinned description editor keeps its own Enter.
export function useListSelection({ items, search, showCount, onPick }) {
  const [selected, setSelected] = useState(0);

  useEffect(() => {
    setSelected(0);
  }, [search, showCount]);

  // Deleting a row can leave the stored index past the end.
  const current = Math.min(selected, items.length - 1);

  const handleKeyDown = (e) => {
    if (e.ctrlKey || e.metaKey) return;

    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      if (e.altKey || e.shiftKey) return;

      e.preventDefault();

      if (items.length === 0) return;

      setSelected(
        e.key === "ArrowDown" ? Math.min(current + 1, items.length - 1) : Math.max(current - 1, 0)
      );
    } else if (e.key === "Enter") {
      if (current < 0) return;

      e.preventDefault();
      onPick(items[current].content, e.altKey);
    }
  };

  const handlerRef = useRef(handleKeyDown);

  useEffect(() => {
    handlerRef.current = handleKeyDown;
  });

  useEffect(() => {
    const onKey = (e) => {
      const tag = e.target.tagName;
      if (tag === "INPUT" || tag === "TEXTAREA") return;
      handlerRef.current(e);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  return { selectedIndex: current, handleKeyDown };
}
