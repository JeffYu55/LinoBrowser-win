import React, { useMemo, useState } from "react";
import { rankOmniboxCandidates } from "../core/omnibox.ts";
import type { HistoryCandidate, TabItem } from "../core/types.ts";

interface OmniboxModalProps {
  open: boolean;
  tabs: TabItem[];
  history: HistoryCandidate[];
  onClose: () => void;
  onSubmitUrl: (url: string, tabId?: string) => void;
}

export const OmniboxModal: React.FC<OmniboxModalProps> = ({
  open,
  tabs,
  history,
  onClose,
  onSubmitUrl,
}) => {
  const [query, setQuery] = useState("");
  const results = useMemo(
    () => rankOmniboxCandidates(query, tabs, history),
    [query, tabs, history]
  );

  if (!open) return null;

  return (
    <div
      className="fixed inset-0 z-50 bg-black/50 flex items-start justify-center pt-24"
      onClick={onClose}
    >
      <div
        className="w-full max-w-xl rounded-2xl bg-neutral-900 border border-neutral-700 shadow-2xl overflow-hidden"
        onClick={(e) => e.stopPropagation()}
      >
        <input
          autoFocus
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Escape") onClose();
            if (e.key === "Enter" && results[0]) {
              onSubmitUrl(results[0].url, results[0].tabId);
              setQuery("");
              onClose();
            }
          }}
          placeholder="Search tabs, history (supports Pinyin), or enter URL..."
          className="w-full px-4 py-3.5 bg-transparent text-sm text-white outline-none border-b border-neutral-800"
        />
        <div className="max-h-72 overflow-y-auto divide-y divide-neutral-800/60">
          {results.map((r, idx) => (
            <button
              key={`${r.kind}-${r.url}-${idx}`}
              onClick={() => {
                onSubmitUrl(r.url, r.tabId);
                setQuery("");
                onClose();
              }}
              className="w-full px-4 py-2.5 text-left hover:bg-neutral-800 flex items-center justify-between text-xs"
            >
              <div className="truncate pr-3">
                <div className="text-neutral-100 font-medium truncate">{r.title}</div>
                <div className="text-neutral-500 truncate">{r.url}</div>
              </div>
              <span className="text-[10px] uppercase px-1.5 py-0.5 rounded bg-neutral-800 text-neutral-400">
                {r.kind}
              </span>
            </button>
          ))}
        </div>
      </div>
    </div>
  );
};
