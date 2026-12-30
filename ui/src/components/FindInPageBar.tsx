import React, { useState } from "react";

interface FindInPageBarProps {
  open: boolean;
  onClose: () => void;
  onFind: (query: string, forward: boolean) => void;
}

export const FindInPageBar: React.FC<FindInPageBarProps> = ({ open, onClose, onFind }) => {
  const [query, setQuery] = useState("");
  if (!open) return null;

  return (
    <div className="fixed top-10 right-6 z-40 flex items-center gap-1.5 rounded-xl bg-neutral-900 border border-neutral-700 px-3 py-1.5 shadow-xl">
      <input
        autoFocus
        value={query}
        onChange={(e) => {
          setQuery(e.target.value);
          onFind(e.target.value, true);
        }}
        onKeyDown={(e) => {
          if (e.key === "Escape") onClose();
          if (e.key === "Enter") onFind(query, !e.shiftKey);
        }}
        placeholder="Find in page..."
        className="w-52 bg-transparent text-xs text-white outline-none"
      />
      <button
        onClick={() => onFind(query, false)}
        className="px-1.5 py-0.5 rounded hover:bg-neutral-800 text-xs text-neutral-300"
        title="Previous match"
      >
        ↑
      </button>
      <button
        onClick={() => onFind(query, true)}
        className="px-1.5 py-0.5 rounded hover:bg-neutral-800 text-xs text-neutral-300"
        title="Next match"
      >
        ↓
      </button>
      <button
        onClick={onClose}
        className="px-1.5 py-0.5 rounded hover:bg-neutral-800 text-xs text-neutral-400"
        aria-label="Close find bar"
      >
        ✕
      </button>
    </div>
  );
};
