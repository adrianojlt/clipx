import { useState } from "react";
import {
  pinItem,
  deleteHistoryItem,
  pinItemToSession,
  logError,
} from "../services/clipboardService";
import HistoryItem from "./HistoryItem";
import { useListSelection } from "../hooks/useListSelection";

export default function HistoryTab({
  history,
  historySearch,
  setHistorySearch,
  historySearchRef,
  currentClipboard,
  showCount,
  pinnedSet,
  pinnedHiddenSet,
  sessions,
  onCopy,
  onDataChanged,
}) {
  const [confirmDeleteHistoryId, setConfirmDeleteHistoryId] = useState(null);

  const filteredHistory = history.filter((item) =>
    item.content.toLowerCase().includes(historySearch.toLowerCase())
  );

  const { selectedIndex, handleKeyDown } = useListSelection({
    items: filteredHistory,
    search: historySearch,
    showCount,
    onPick: onCopy,
  });

  const handlePin = async (content) => {
    try {
      await pinItem(content);
      await onDataChanged();
    } catch (e) {
      await logError("error", `Failed to pin item: ${e}`);
    }
  };

  const handleDeleteHistory = async (id) => {
    try {
      await deleteHistoryItem(id);
      setConfirmDeleteHistoryId(null);
      await onDataChanged();
    } catch (e) {
      await logError("error", `Failed to delete history item: ${e}`);
    }
  };

  const handlePinToSession = async (content, sessionId) => {
    try {
      await pinItemToSession(content, sessionId);
      await onDataChanged();
    } catch (e) {
      await logError("error", `Failed to pin to session: ${e}`);
    }
  };

  return (
    <>
      <div className="search-bar">
        <input
          ref={historySearchRef}
          className="search-input"
          type="text"
          autoComplete="off"
          autoCorrect="off"
          spellCheck={false}
          placeholder="Search history..."
          value={historySearch}
          onChange={(e) => setHistorySearch(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Escape") {
              e.stopPropagation();
              e.target.blur();
              return;
            }
            handleKeyDown(e);
          }}
        />
      </div>
      <div className="list">
        {history.length === 0 && <div className="empty">No history</div>}
        {filteredHistory.map((item, index) => (
          <HistoryItem
            key={item.id}
            index={index + 1}
            item={item}
            isCurrentClipboard={item.content === currentClipboard}
            isSelected={index === selectedIndex}
            isPinned={pinnedSet.has(item.content)}
            isHidden={pinnedHiddenSet.has(item.content)}
            confirmDeleteId={confirmDeleteHistoryId}
            sessions={sessions}
            onCopy={onCopy}
            onPin={handlePin}
            onPinToSession={handlePinToSession}
            onRequestDelete={setConfirmDeleteHistoryId}
            onConfirmDelete={handleDeleteHistory}
            onCancelDelete={() => setConfirmDeleteHistoryId(null)}
          />
        ))}
      </div>
    </>
  );
}
