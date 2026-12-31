import type { BrowserShellState, SpaceHotEvent, SpaceItem, TabItem } from "./types.ts";

export type ShellAction =
  | { type: "switchSpace"; spaceId: string }
  | { type: "activateTab"; tabId: string }
  | { type: "openTab"; tab: TabItem }
  | { type: "closeTab"; tabId: string }
  | { type: "updateTabMeta"; tabId: string; title?: string; url?: string }
  | { type: "setTabFrozen"; tabId: string; frozen: boolean }
  | { type: "toggleSplit"; tabId: string | null }
  | { type: "toggleSidebar" }
  | { type: "setOmnibox"; open: boolean }
  | { type: "setSettings"; open: boolean; section?: BrowserShellState["activeSettingsSection"] }
  | { type: "updateSpaceEnv"; spaceId: string; env: SpaceItem["env"] }
  | { type: "rotateSpaceFpSeed"; spaceId: string; newSeedHex: string }
  | { type: "addSpace"; space: SpaceItem }
  | { type: "deleteSpace"; spaceId: string }
  | { type: "applySpaceHotEvent"; event: SpaceHotEvent };

export function createInitialState(): BrowserShellState {
  const defaultSpaceId = "00000000-0000-4000-8000-000000000001";
  const workSpaceId = "00000000-0000-4000-8000-000000000002";
  return {
    spaces: [
      {
        id: defaultSpaceId,
        name: "Personal",
        emoji: "🌐",
        env: {
          isIsolationEnabled: true,
          devicePresetId: "win11-rtx4060-16c",
          isEphemeral: false,
          fpSeedHex: "0x811c9dc5",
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
      },
      {
        id: workSpaceId,
        name: "Agent Ops",
        emoji: "🤖",
        env: {
          isIsolationEnabled: true,
          devicePresetId: "win11-intel-iris-xe-8c",
          isEphemeral: false,
          fpSeedHex: "0x4f9a2b17",
          webgpuMode: "matchPreset",
          screenIsolationEnabled: true,
          clientRectsFarblingEnabled: true,
          mediaDevicesSpoofEnabled: true,
          speechVoicesIsolationEnabled: true,
          timezoneLabel: "Asia/Tokyo",
          languageLabel: "ja-JP",
          fontIsolationEnabled: true,
          preventWebRTCLeak: true,
          proxyLabel: "Tokyo VLESS",
          proxyStatus: "connected",
        },
        privacy: {
          blockThirdPartyTrackers: true,
          blockFingerprinting: true,
          adBlockEnabled: true,
          blockRegional: true,
          blockAnnoyances: true,
          cookiesPolicy: "blockThirdParty",
        },
      },
    ],
    activeSpaceId: defaultSpaceId,
    folders: [
      {
        id: "folder-pinned-default",
        spaceId: defaultSpaceId,
        name: "Pinned Workspace",
        isCollapsed: false,
      },
    ],
    tabs: [
      {
        id: "tab-welcome",
        spaceId: defaultSpaceId,
        url: "https://thelino.org",
        title: "Lino Browser",
        type: "normal",
        sortOrder: 1,
        isFrozen: false,
        isAgentLeased: false,
      },
    ],
    activeTabId: "tab-welcome",
    splitTabId: null,
    downloads: [],
    activeMedia: null,
    sidebarCollapsed: false,
    omniboxOpen: false,
    onboardingOpen: false,
    settingsOpen: false,
    activeSettingsSection: "spaces",
    agentActiveSession: null,
  };
}

export function shellReducer(state: BrowserShellState, action: ShellAction): BrowserShellState {
  switch (action.type) {
    case "switchSpace": {
      const spaceTabs = state.tabs.filter((t) => t.spaceId === action.spaceId);
      return {
        ...state,
        activeSpaceId: action.spaceId,
        activeTabId: spaceTabs[0]?.id ?? null,
        splitTabId: null,
      };
    }
    case "activateTab":
      return {
        ...state,
        activeTabId: action.tabId,
        tabs: state.tabs.map((t) =>
          t.id === action.tabId ? { ...t, isFrozen: false } : t
        ),
      };
    case "openTab":
      return {
        ...state,
        tabs: [action.tab, ...state.tabs],
        activeSpaceId: action.tab.spaceId,
        activeTabId: action.tab.id,
      };
    case "closeTab": {
      const nextTabs = state.tabs.filter((t) => t.id !== action.tabId);
      const nextActive =
        state.activeTabId === action.tabId
          ? nextTabs.find((t) => t.spaceId === state.activeSpaceId)?.id ?? null
          : state.activeTabId;
      return {
        ...state,
        tabs: nextTabs,
        activeTabId: nextActive,
        splitTabId: state.splitTabId === action.tabId ? null : state.splitTabId,
      };
    }
    case "updateTabMeta":
      return {
        ...state,
        tabs: state.tabs.map((t) =>
          t.id === action.tabId
            ? {
                ...t,
                title: action.title !== undefined && action.title.length > 0 ? action.title : t.title,
                url: action.url !== undefined && action.url.length > 0 ? action.url : t.url,
              }
            : t
        ),
      };
    case "setTabFrozen":
      return {
        ...state,
        tabs: state.tabs.map((t) =>
          t.id === action.tabId ? { ...t, isFrozen: action.frozen } : t
        ),
      };
    case "toggleSplit":
      return { ...state, splitTabId: action.tabId };
    case "toggleSidebar":
      return { ...state, sidebarCollapsed: !state.sidebarCollapsed };
    case "setOmnibox":
      return { ...state, omniboxOpen: action.open };
    case "setSettings":
      return {
        ...state,
        settingsOpen: action.open,
        activeSettingsSection: action.section ?? state.activeSettingsSection,
      };
    case "updateSpaceEnv":
      return {
        ...state,
        spaces: state.spaces.map((s) =>
          s.id === action.spaceId ? { ...s, env: action.env } : s
        ),
      };
    case "rotateSpaceFpSeed":
      return {
        ...state,
        spaces: state.spaces.map((s) =>
          s.id === action.spaceId
            ? { ...s, env: { ...s.env, fpSeedHex: action.newSeedHex } }
            : s
        ),
      };
    case "addSpace": {
      const exists = state.spaces.some((s) => s.id === action.space.id);
      const nextSpaces = exists
        ? state.spaces.map((s) => (s.id === action.space.id ? action.space : s))
        : [...state.spaces, action.space];
      return {
        ...state,
        spaces: nextSpaces,
        activeSpaceId: action.space.id,
        activeTabId: state.tabs.find((t) => t.spaceId === action.space.id)?.id ?? null,
        splitTabId: null,
      };
    }
    case "deleteSpace": {
      const remainingSpaces = state.spaces.filter((s) => s.id !== action.spaceId);
      const nextSpaces =
        remainingSpaces.length > 0
          ? remainingSpaces
          : [createInitialState().spaces[0]];
      const nextTabs = state.tabs.filter((t) => t.spaceId !== action.spaceId);
      const nextFolders = state.folders.filter((f) => f.spaceId !== action.spaceId);
      const wasActive = state.activeSpaceId === action.spaceId;
      const nextActiveSpaceId = wasActive ? nextSpaces[0].id : state.activeSpaceId;
      const nextActiveTabId = wasActive
        ? nextTabs.find((t) => t.spaceId === nextActiveSpaceId)?.id ?? null
        : state.activeTabId;
      const splitRemoved =
        state.splitTabId !== null && !nextTabs.some((t) => t.id === state.splitTabId);
      return {
        ...state,
        spaces: nextSpaces,
        tabs: nextTabs,
        folders: nextFolders,
        activeSpaceId: nextActiveSpaceId,
        activeTabId: nextActiveTabId,
        splitTabId: splitRemoved ? null : state.splitTabId,
      };
    }
    case "applySpaceHotEvent": {
      const ev = action.event;
      if (ev.type === "created") {
        return shellReducer(state, { type: "addSpace", space: ev.space });
      }
      if (ev.type === "updated") {
        const exists = state.spaces.some((s) => s.id === ev.space.id);
        return {
          ...state,
          spaces: exists
            ? state.spaces.map((s) => (s.id === ev.space.id ? ev.space : s))
            : [...state.spaces, ev.space],
        };
      }
      return shellReducer(state, { type: "deleteSpace", spaceId: ev.spaceId });
    }
  }
}
