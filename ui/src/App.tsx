import React, { useEffect, useReducer, useState } from "react";
import { DownloadsWidget } from "./components/DownloadsWidget.tsx";
import { FindInPageBar } from "./components/FindInPageBar.tsx";
import { FloatingMediaPlayer } from "./components/FloatingMediaPlayer.tsx";
import { OmniboxModal } from "./components/OmniboxModal.tsx";
import { OnboardingModal } from "./components/OnboardingModal.tsx";
import { SettingsModal } from "./components/SettingsModal.tsx";
import { Sidebar } from "./components/Sidebar.tsx";
import { createInitialState, shellReducer } from "./core/store.ts";

export const App: React.FC = () => {
  const [state, dispatch] = useReducer(shellReducer, undefined, createInitialState);
  const [findOpen, setFindOpen] = useState(false);
  const [onboardingOpen, setOnboardingOpen] = useState(state.onboardingOpen);
  const activeSpace =
    state.spaces.find((s) => s.id === state.activeSpaceId) ?? state.spaces[0];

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
        window.linoHost?.createTab(state.activeSpaceId, "about:blank");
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
            window.linoHost?.createTab(activeSpace.id, "about:blank");
          }}
          onOpenOmnibox={() => dispatch({ type: "setOmnibox", open: true })}
          onOpenSettings={() => dispatch({ type: "setSettings", open: true })}
        />
      )}

      {/* Native CEF Browser content host viewport placeholder */}
      <main className="flex-1 flex flex-col bg-neutral-950">
        <div className="lino-drag-region h-8 flex items-center justify-end px-2 gap-1 border-b border-neutral-900">
          <button
            onClick={() => window.linoHost?.windowAction("minimize")}
            className="lino-no-drag px-2.5 py-0.5 text-xs text-neutral-400 hover:bg-neutral-800 rounded"
          >
            ─
          </button>
          <button
            onClick={() => window.linoHost?.windowAction("maximize")}
            className="lino-no-drag px-2.5 py-0.5 text-xs text-neutral-400 hover:bg-neutral-800 rounded"
          >
            □
          </button>
          <button
            onClick={() => window.linoHost?.windowAction("close")}
            className="lino-no-drag px-2.5 py-0.5 text-xs text-neutral-400 hover:bg-rose-600 hover:text-white rounded"
          >
            ✕
          </button>
        </div>
        <div id="cef-content-slot" className="flex-1" />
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
            window.linoHost?.navigate(state.activeTabId, url);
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
