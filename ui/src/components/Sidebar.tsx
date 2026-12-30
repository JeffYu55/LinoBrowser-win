import React from "react";
import type { SpaceItem, TabItem } from "../core/types.ts";

interface SidebarProps {
  spaces: SpaceItem[];
  activeSpace: SpaceItem;
  tabs: TabItem[];
  activeTabId: string | null;
  onSelectSpace: (spaceId: string) => void;
  onCreateSpace: () => void;
  onDeleteSpace: (spaceId: string) => void;
  onSelectTab: (tabId: string) => void;
  onCloseTab: (tabId: string) => void;
  onNewTab: () => void;
  onOpenOmnibox: () => void;
  onOpenSettings: () => void;
}

export const Sidebar: React.FC<SidebarProps> = ({
  spaces,
  activeSpace,
  tabs,
  activeTabId,
  onSelectSpace,
  onCreateSpace,
  onDeleteSpace,
  onSelectTab,
  onCloseTab,
  onNewTab,
  onOpenOmnibox,
  onOpenSettings,
}) => {
  const spaceTabs = tabs.filter((t) => t.spaceId === activeSpace.id);
  const proxyBadgeColor =
    activeSpace.env.proxyStatus === "connected"
      ? "bg-emerald-500/20 text-emerald-300 border-emerald-500/30"
      : activeSpace.env.proxyStatus === "failClosed"
      ? "bg-rose-500/20 text-rose-300 border-rose-500/30"
      : "bg-neutral-800 text-neutral-400 border-neutral-700";

  return (
    <aside className="w-64 h-full flex flex-col bg-neutral-900/95 border-r border-neutral-800 p-2.5 gap-2">
      {/* Window drag bar + Space header */}
      <div className="lino-drag-region flex items-center justify-between px-1 py-1">
        <div className="flex items-center gap-2 min-w-0">
          <span className="text-lg">{activeSpace.emoji}</span>
          <span className="text-sm font-semibold truncate">{activeSpace.name}</span>
        </div>
        <button
          onClick={onOpenSettings}
          className="lino-no-drag text-xs px-2 py-1 rounded-md bg-neutral-800 hover:bg-neutral-700 text-neutral-300"
          title="Settings"
        >
          ⚙
        </button>
      </div>

      {/* Omnibox trigger */}
      <button
        onClick={onOpenOmnibox}
        className="w-full text-left px-3 py-1.5 rounded-lg bg-neutral-800/80 hover:bg-neutral-800 border border-neutral-700/70 text-xs text-neutral-400 flex items-center justify-between"
      >
        <span>Search or enter URL...</span>
        <kbd className="text-[10px] text-neutral-500">Ctrl+L</kbd>
      </button>

      {/* Isolation & Proxy Status Pill */}
      <div className="flex flex-wrap gap-1.5 px-0.5">
        <span className={`text-[11px] px-2 py-0.5 rounded-full border ${proxyBadgeColor}`}>
          {activeSpace.env.proxyLabel}
        </span>
        {activeSpace.env.isIsolationEnabled && (
          <span className="text-[11px] px-2 py-0.5 rounded-full border bg-sky-500/15 text-sky-300 border-sky-500/30">
            Isolated · {activeSpace.env.fontIsolationEnabled ? "Fonts" : "FP"}
          </span>
        )}
      </div>

      {/* New Tab */}
      <button
        onClick={onNewTab}
        className="w-full text-left px-2.5 py-1.5 rounded-lg text-xs text-neutral-300 hover:bg-neutral-800 flex items-center gap-2"
      >
        <span>＋</span>
        <span>New Tab</span>
      </button>

      {/* Tab list */}
      <div className="flex-1 overflow-y-auto space-y-1 pr-0.5">
        {spaceTabs.map((tab) => {
          const isActive = tab.id === activeTabId;
          return (
            <div
              key={tab.id}
              onClick={() => onSelectTab(tab.id)}
              className={`group flex items-center justify-between px-2.5 py-1.5 rounded-lg cursor-pointer text-xs border transition ${
                tab.isAgentLeased
                  ? "agent-shimmer border bg-neutral-800/90"
                  : isActive
                  ? "bg-neutral-800 border-neutral-700 text-white"
                  : "border-transparent text-neutral-300 hover:bg-neutral-800/60"
              } ${tab.isFrozen ? "opacity-55" : ""}`}
            >
              <span className="truncate flex items-center gap-1.5">
                {tab.isFrozen && <span title="Frozen (0% CPU)">❄</span>}
                {tab.title || tab.url}
              </span>
              <button
                onClick={(e) => {
                  e.stopPropagation();
                  onCloseTab(tab.id);
                }}
                className="opacity-0 group-hover:opacity-100 text-neutral-400 hover:text-white px-1"
                aria-label="Close tab"
              >
                ×
              </button>
            </div>
          );
        })}
      </div>

      {/* Bottom Space switcher + Live Hot Create / Hot Delete */}
      <div className="pt-2 border-t border-neutral-800 flex items-center justify-between gap-1.5">
        <div className="flex items-center gap-1.5 overflow-x-auto">
          {spaces.map((sp) => (
            <button
              key={sp.id}
              onClick={() => onSelectSpace(sp.id)}
              title={`${sp.name} (${sp.env.proxyLabel})`}
              className={`px-2 py-1 rounded-md text-sm transition ${
                sp.id === activeSpace.id
                  ? "bg-neutral-700 ring-1 ring-neutral-500"
                  : "hover:bg-neutral-800 opacity-70 hover:opacity-100"
              }`}
            >
              {sp.emoji}
            </button>
          ))}
        </div>
        <div className="flex items-center gap-1 shrink-0">
          <button
            onClick={onCreateSpace}
            title="Hot-Create New Isolated Space"
            className="px-2 py-1 rounded-md text-xs bg-neutral-800 hover:bg-neutral-700 text-emerald-300"
          >
            ＋
          </button>
          {spaces.length > 1 && (
            <button
              onClick={() => onDeleteSpace(activeSpace.id)}
              title="Hot-Delete Active Space"
              className="px-2 py-1 rounded-md text-xs bg-neutral-800 hover:bg-rose-900/70 text-neutral-400 hover:text-rose-200"
            >
              🗑
            </button>
          )}
        </div>
      </div>
    </aside>
  );
};
