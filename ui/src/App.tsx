import React, { useEffect, useReducer, useRef, useState } from "react";
import { DownloadsWidget } from "./components/DownloadsWidget.tsx";
import { FindInPageBar } from "./components/FindInPageBar.tsx";
import { FloatingMediaPlayer } from "./components/FloatingMediaPlayer.tsx";
import { OmniboxModal } from "./components/OmniboxModal.tsx";
import { OnboardingModal } from "./components/OnboardingModal.tsx";
import { SettingsModal } from "./components/SettingsModal.tsx";
import { Sidebar } from "./components/Sidebar.tsx";
import { createInitialState, shellReducer } from "./core/store.ts";
import type { SpaceHotEvent, SpaceItem } from "./core/types.ts";

function normalizeHostSpaceItem(raw: Record<string, unknown>, fallback: SpaceItem): SpaceItem {
  const envRaw = (raw.env ?? raw.envSettings ?? raw.env_settings ?? {}) as Record<string, unknown>;
  const privRaw = (raw.privacy ?? raw.privacySettings ?? raw.privacy_settings ?? {}) as Record<string, unknown>;
  return {
    id: String(raw.id ?? `space-${Date.now()}`),
    name: String(raw.name ?? "New Space"),
    emoji: String(raw.emoji ?? "🌐"),
    env: {
      ...fallback.env,
      isIsolationEnabled: Boolean(envRaw.isIsolationEnabled ?? envRaw.is_isolation_enabled ?? true),
      devicePresetId: String(envRaw.devicePresetId ?? envRaw.device_preset_id ?? fallback.env.devicePresetId),
      isEphemeral: Boolean(raw.isEphemeral ?? raw.is_ephemeral ?? envRaw.isEphemeral ?? false),
      fpSeedHex: String(envRaw.fpSeedHex ?? envRaw.fp_seed_hex ?? fallback.env.fpSeedHex),
    },
    privacy: {
      ...fallback.privacy,
      adBlockEnabled: Boolean(privRaw.adBlockEnabled ?? privRaw.ad_block_enabled ?? true),
    },
  };
}

export const App: React.FC = () => {
  const [state, dispatch] = useReducer(shellReducer, undefined, createInitialState);
  const [findOpen, setFindOpen] = useState(false);
  const [onboardingOpen, setOnboardingOpen] = useState(state.onboardingOpen);
  const contentSlotRef = useRef<HTMLDivElement | null>(null);
  const activeSpace =
    state.spaces.find((s) => s.id === state.activeSpaceId) ?? state.spaces[0];
  const activeTab =
    state.tabs.find((t) => t.id === state.activeTabId) ?? null;
  const isOverlayOpen =
    state.omniboxOpen || state.settingsOpen || onboardingOpen || findOpen;

  // Keep native CEF webview child HWND aligned to #cef-content-slot across resizes and sidebar toggles.
  useEffect(() => {
    const el = contentSlotRef.current;
    if (!el) return;
    const syncBounds = () => {
      const rect = el.getBoundingClientRect();
      const dpr = window.devicePixelRatio || 1;
      window.linoHost?.setContentBounds?.(
        Math.round(rect.left * dpr),
        Math.round(rect.top * dpr),
        Math.round(rect.width * dpr),
        Math.round(rect.height * dpr)
      );
    };
    syncBounds();
    const ro = new ResizeObserver(syncBounds);
    ro.observe(el);
    window.addEventListener("resize", syncBounds);
    return () => {
      ro.disconnect();
      window.removeEventListener("resize", syncBounds);
    };
  }, [state.sidebarCollapsed]);

  // Hide native child webview while UI modals are open so overlays are never occluded by the HWND.
  useEffect(() => {
    window.linoHost?.setOverlayOpen?.(isOverlayOpen);
  }, [isOverlayOpen]);

  // Subscribe to real-time Space hot-create / hot-update / hot-delete push events from C++ Host & lino-agent CLI
  useEffect(() => {
    const onSpaceEvent = (ev: Event) => {
      const detail = (ev as CustomEvent<Record<string, unknown>>).detail;
      if (!detail || typeof detail.type !== "string") return;
      if (detail.type === "deleted") {
        const sid = String(detail.spaceId ?? detail.space_id ?? "");
        if (sid) {
          dispatch({ type: "applySpaceHotEvent", event: { type: "deleted", spaceId: sid } });
        }
        return;
      }
      if ((detail.type === "created" || detail.type === "updated") && detail.space && typeof detail.space === "object") {
        const normalized: SpaceHotEvent = {
          type: detail.type,
          seq: typeof detail.seq === "number" ? detail.seq : undefined,
          space: normalizeHostSpaceItem(detail.space as Record<string, unknown>, createInitialState().spaces[0]),
        };
        dispatch({ type: "applySpaceHotEvent", event: normalized });
      }
    };
    const onTabEvent = (ev: Event) => {
      const detail = (ev as CustomEvent<Record<string, unknown>>).detail;
      if (!detail || typeof detail.type !== "string") return;
      if (detail.type === "titleChanged" && typeof detail.tabId === "string") {
        dispatch({ type: "updateTabMeta", tabId: detail.tabId, title: String(detail.title ?? "") });
      } else if (detail.type === "urlChanged" && typeof detail.tabId === "string") {
        dispatch({ type: "updateTabMeta", tabId: detail.tabId, url: String(detail.url ?? "") });
      } else if (detail.type === "popupOpened" && typeof detail.tabId === "string") {
        dispatch({
          type: "openTab",
          tab: {
            id: detail.tabId,
            spaceId: String(detail.spaceId ?? state.activeSpaceId),
            url: String(detail.url ?? "about:blank"),
            title: String(detail.url ?? "New Tab"),
            type: "normal",
            sortOrder: Date.now(),
            isFrozen: false,
            isAgentLeased: false,
          },
        });
      }
    };
    const onShortcut = (ev: Event) => {
      const action = (ev as CustomEvent<{ action?: string }>).detail?.action;
      if (action === "open_omnibox") {
        dispatch({ type: "setOmnibox", open: true });
      } else if (action === "find_in_page") {
        setFindOpen(true);
      } else if (action === "toggle_sidebar") {
        dispatch({ type: "toggleSidebar" });
      } else if (action === "new_tab") {
        const id = `tab-${Date.now()}`;
        dispatch({
          type: "openTab",
          tab: {
            id,
            spaceId: state.activeSpaceId,
            url: "about:blank",
            title: "New Tab",
            type: "normal",
            sortOrder: Date.now(),
            isFrozen: false,
            isAgentLeased: false,
          },
        });
        window.linoHost?.createTab(state.activeSpaceId, "about:blank", id);
      } else if (action === "close_tab" && state.activeTabId) {
        dispatch({ type: "closeTab", tabId: state.activeTabId });
        window.linoHost?.closeTab(state.activeTabId);
      }
    };
    window.addEventListener("lino:space-event", onSpaceEvent);
    window.addEventListener("lino:tab-event", onTabEvent);
    window.addEventListener("lino:shortcut", onShortcut);
    return () => {
      window.removeEventListener("lino:space-event", onSpaceEvent);
      window.removeEventListener("lino:tab-event", onTabEvent);
      window.removeEventListener("lino:shortcut", onShortcut);
    };
  }, [state.activeSpaceId, state.activeTabId]);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.ctrlKey && e.key.toLowerCase() === "l") {
        e.preventDefault();
        dispatch({ type: "setOmnibox", open: true });
      } else if (e.ctrlKey && e.key.toLowerCase() === "f") {
        e.preventDefault();
        setFindOpen(true);
      } else if (e.ctrlKey && e.key.toLowerCase() === "t") {
        e.preventDefault();
        const id = `tab-${Date.now()}`;
        dispatch({
          type: "openTab",
          tab: {
            id,
            spaceId: state.activeSpaceId,
            url: "about:blank",
            title: "New Tab",
            type: "normal",
            sortOrder: Date.now(),
            isFrozen: false,
            isAgentLeased: false,
          },
        });
        window.linoHost?.createTab(state.activeSpaceId, "about:blank", id);
      } else if (e.ctrlKey && e.key.toLowerCase() === "b") {
        e.preventDefault();
        dispatch({ type: "toggleSidebar" });
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [state.activeSpaceId]);

  return (
    <div className="h-screen w-screen flex bg-neutral-950 text-neutral-100">
      {!state.sidebarCollapsed && (
        <Sidebar
          spaces={state.spaces}
          activeSpace={activeSpace}
          tabs={state.tabs}
          activeTabId={state.activeTabId}
          onSelectSpace={(spaceId) => {
            dispatch({ type: "switchSpace", spaceId });
            window.linoHost?.switchSpace(spaceId);
          }}
          onCreateSpace={() => {
            const idx = state.spaces.length + 1;
            const id = `space-hot-${Date.now()}`;
            const seedNum = (Math.floor(Math.random() * 0xffffffff) >>> 0);
            const newSpace: SpaceItem = {
              id,
              name: `Space ${idx}`,
              emoji: "⚡",
              env: {
                isIsolationEnabled: true,
                devicePresetId: "win11-rtx4060-16c",
                isEphemeral: false,
                fpSeedHex: `0x${seedNum.toString(16).padStart(8, "0")}`,
                webgpuMode: "matchPreset",
                screenIsolationEnabled: true,
                clientRectsFarblingEnabled: true,
                mediaDevicesSpoofEnabled: true,
                speechVoicesIsolationEnabled: true,
                timezoneLabel: "Follow Proxy",
                languageLabel: "Match IP",
                fontIsolationEnabled: true,
                preventWebRTCLeak: true,
                proxyLabel: "System Proxy",
                proxyStatus: "system",
              },
              privacy: {
                blockThirdPartyTrackers: true,
                blockFingerprinting: true,
                adBlockEnabled: true,
                blockRegional: true,
                blockAnnoyances: false,
                cookiesPolicy: "allowAll",
              },
            };
            if (window.linoHost?.createSpace) {
              window.linoHost.createSpace(
                newSpace.name,
                newSpace.emoji,
                false,
                newSpace.env.devicePresetId
              );
            } else {
              dispatch({ type: "addSpace", space: newSpace });
            }
          }}
          onDeleteSpace={(spaceId) => {
            window.linoHost?.deleteSpace?.(spaceId, true);
            dispatch({ type: "deleteSpace", spaceId });
          }}
          onSelectTab={(tabId) => {
            dispatch({ type: "activateTab", tabId });
            window.linoHost?.activateTab(tabId);
          }}
          onCloseTab={(tabId) => {
            dispatch({ type: "closeTab", tabId });
            window.linoHost?.closeTab(tabId);
          }}
          onNewTab={() => {
            const id = `tab-${Date.now()}`;
            dispatch({
              type: "openTab",
              tab: {
                id,
                spaceId: activeSpace.id,
                url: "about:blank",
                title: "New Tab",
                type: "normal",
                sortOrder: Date.now(),
                isFrozen: false,
                isAgentLeased: false,
              },
            });
            window.linoHost?.createTab(activeSpace.id, "about:blank", id);
          }}
          onOpenOmnibox={() => dispatch({ type: "setOmnibox", open: true })}
          onOpenSettings={() => dispatch({ type: "setSettings", open: true })}
        />
      )}

      {/* Native CEF Browser content host viewport */}
      <main className="flex-1 flex flex-col bg-neutral-950 min-w-0">
        <div className="lino-drag-region h-8 flex items-center justify-between px-2 gap-2 border-b border-neutral-900">
          <div className="lino-no-drag flex items-center gap-1 min-w-0">
            <button
              onClick={() => dispatch({ type: "toggleSidebar" })}
              title="Toggle Sidebar (Ctrl+B)"
              className="px-2 py-0.5 text-xs text-neutral-400 hover:bg-neutral-800 rounded"
            >
              ☰
            </button>
            <button
              onClick={() => window.linoHost?.goBack?.()}
              title="Back"
              className="px-2 py-0.5 text-xs text-neutral-400 hover:bg-neutral-800 rounded"
            >
              ←
            </button>
            <button
              onClick={() => window.linoHost?.goForward?.()}
              title="Forward"
              className="px-2 py-0.5 text-xs text-neutral-400 hover:bg-neutral-800 rounded"
            >
              →
            </button>
            <button
              onClick={() => window.linoHost?.reload?.()}
              title="Reload"
              className="px-2 py-0.5 text-xs text-neutral-400 hover:bg-neutral-800 rounded"
            >
              ↻
            </button>
            <button
              onClick={() => dispatch({ type: "setOmnibox", open: true })}
              className="ml-1 px-2.5 py-0.5 text-xs text-neutral-400 hover:text-neutral-200 hover:bg-neutral-800/70 rounded truncate max-w-md"
              title="Open Omnibox (Ctrl+L)"
            >
              {activeTab?.url || "Search or enter URL..."}
            </button>
          </div>
          <div className="lino-no-drag flex items-center gap-1 shrink-0">
            <button
              onClick={() => window.linoHost?.windowAction("minimize")}
              className="px-2.5 py-0.5 text-xs text-neutral-400 hover:bg-neutral-800 rounded"
            >
              ─
            </button>
            <button
              onClick={() => window.linoHost?.windowAction("maximize")}
              className="px-2.5 py-0.5 text-xs text-neutral-400 hover:bg-neutral-800 rounded"
            >
              □
            </button>
            <button
              onClick={() => window.linoHost?.windowAction("close")}
              className="px-2.5 py-0.5 text-xs text-neutral-400 hover:bg-rose-600 hover:text-white rounded"
            >
              ✕
            </button>
          </div>
        </div>
        <div id="cef-content-slot" ref={contentSlotRef} className="flex-1" />
      </main>

      <OmniboxModal
        open={state.omniboxOpen}
        tabs={state.tabs.filter((t) => t.spaceId === activeSpace.id)}
        history={[]}
        onClose={() => dispatch({ type: "setOmnibox", open: false })}
        onSubmitUrl={(url, tabId) => {
          if (tabId) {
            dispatch({ type: "activateTab", tabId });
            window.linoHost?.activateTab(tabId);
          } else if (state.activeTabId) {
            dispatch({ type: "updateTabMeta", tabId: state.activeTabId, url });
            window.linoHost?.navigate(state.activeTabId, url);
          } else {
            const id = `tab-${Date.now()}`;
            dispatch({
              type: "openTab",
              tab: {
                id,
                spaceId: activeSpace.id,
                url,
                title: url,
                type: "normal",
                sortOrder: Date.now(),
                isFrozen: false,
                isAgentLeased: false,
              },
            });
            window.linoHost?.createTab(activeSpace.id, url, id);
          }
        }}
      />

      <OnboardingModal
        open={onboardingOpen}
        onComplete={() => setOnboardingOpen(false)}
      />

      <FindInPageBar
        open={findOpen}
        onClose={() => setFindOpen(false)}
        onFind={() => {}}
      />

      <div className="fixed bottom-14 left-2.5 w-[236px] space-y-1.5 pointer-events-auto">
        <FloatingMediaPlayer
          media={state.activeMedia}
          onTogglePlay={() => {}}
          onToggleMute={() => {}}
          onTogglePiP={() => {}}
        />
        <DownloadsWidget downloads={state.downloads} />
      </div>

      <SettingsModal
        open={state.settingsOpen}
        section={state.activeSettingsSection}
        activeSpace={activeSpace}
        onSelectSection={(section) =>
          dispatch({ type: "setSettings", open: true, section })
        }
        onUpdateSpaceEnv={(spaceId, env) =>
          dispatch({ type: "updateSpaceEnv", spaceId, env })
        }
        onClose={() => dispatch({ type: "setSettings", open: false })}
      />
    </div>
  );
};
