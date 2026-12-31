export type TabType = "normal" | "pinned" | "fav";

export interface SpaceEnvironmentView {
  isIsolationEnabled: boolean;
  devicePresetId: string;
  isEphemeral: boolean;
  fpSeedHex: string;
  webgpuMode: "matchPreset" | "disabled";
  screenIsolationEnabled: boolean;
  clientRectsFarblingEnabled: boolean;
  mediaDevicesSpoofEnabled: boolean;
  speechVoicesIsolationEnabled: boolean;
  timezoneLabel: string;
  languageLabel: string;
  fontIsolationEnabled: boolean;
  preventWebRTCLeak: boolean;
  proxyLabel: string;
  proxyStatus: "system" | "connected" | "failClosed";
}

export interface SpacePrivacyView {
  blockThirdPartyTrackers: boolean;
  blockFingerprinting: boolean;
  adBlockEnabled: boolean;
  blockRegional: boolean;
  blockAnnoyances: boolean;
  cookiesPolicy: "allowAll" | "blockThirdParty" | "blockAll";
}

export interface SpaceItem {
  id: string;
  name: string;
  emoji: string;
  env: SpaceEnvironmentView;
  privacy: SpacePrivacyView;
}

export interface TabItem {
  id: string;
  spaceId: string;
  url: string;
  title: string;
  type: TabType;
  sortOrder: number;
  isFrozen: boolean;
  isAgentLeased: boolean;
  folderId?: string;
}

export interface HistoryCandidate {
  url: string;
  title: string;
  visitCount: number;
  pinyinInitials?: string;
}

export interface FolderItem {
  id: string;
  spaceId: string;
  name: string;
  isCollapsed: boolean;
}

export interface DownloadItemView {
  id: number;
  fileName: string;
  progress: number;
  status: "inProgress" | "paused" | "completed" | "cancelled";
}

export interface ActiveMediaView {
  tabId: string;
  title: string;
  isPlaying: boolean;
  isMuted: boolean;
}

export type SettingsSectionId =
  | "general"
  | "spaces"
  | "proxies"
  | "privacy"
  | "passwords"
  | "extensions"
  | "userscripts"
  | "search"
  | "importer"
  | "shortcuts"
  | "agent";

export interface BrowserShellState {
  spaces: SpaceItem[];
  activeSpaceId: string;
  folders: FolderItem[];
  tabs: TabItem[];
  activeTabId: string | null;
  splitTabId: string | null;
  downloads: DownloadItemView[];
  activeMedia: ActiveMediaView | null;
  sidebarCollapsed: boolean;
  omniboxOpen: boolean;
  onboardingOpen: boolean;
  settingsOpen: boolean;
  activeSettingsSection: SettingsSectionId;
  agentActiveSession: string | null;
}

export type SpaceHotEvent =
  | { type: "created"; seq?: number; space: SpaceItem }
  | { type: "updated"; seq?: number; space: SpaceItem }
  | { type: "deleted"; seq?: number; spaceId: string };

export interface LinoNativeBridge {
  navigate(tabId: string, url: string): void;
  createTab(spaceId: string, url?: string, tabId?: string): void;
  closeTab(tabId: string): void;
  activateTab(tabId: string): void;
  freezeTab(tabId: string): void;
  switchSpace(spaceId: string): void;
  updateSpaceEnv(spaceId: string, env: SpaceEnvironmentView | string): void;
  createSpace?(name: string, emoji: string, ephemeral: boolean, devicePresetId: string): string;
  deleteSpace?(spaceId: string, purgeProfile?: boolean): boolean;
  rotateFpSeed?(): string;
  windowAction(action: "minimize" | "maximize" | "close" | "drag"): void;
  setContentBounds?(x: number, y: number, width: number, height: number): void;
  setOverlayOpen?(open: boolean): void;
  goBack?(): void;
  goForward?(): void;
  reload?(): void;
}

declare global {
  interface Window {
    linoHost?: LinoNativeBridge;
  }
}
