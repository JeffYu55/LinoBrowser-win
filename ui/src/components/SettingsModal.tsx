import React, { useState } from "react";
import { WINDOWS_DEVICE_PRESETS } from "../core/i18n.ts";
import type {
  SettingsSectionId,
  SpaceEnvironmentView,
  SpaceItem,
} from "../core/types.ts";

interface SettingsModalProps {
  open: boolean;
  section: SettingsSectionId;
  activeSpace: SpaceItem;
  onSelectSection: (s: SettingsSectionId) => void;
  onUpdateSpaceEnv: (spaceId: string, env: SpaceEnvironmentView) => void;
  onClose: () => void;
}

const SECTIONS: { id: SettingsSectionId; label: string }[] = [
  { id: "general", label: "General & Updates" },
  { id: "spaces", label: "Spaces & Environment" },
  { id: "proxies", label: "Proxies (sing-box)" },
  { id: "privacy", label: "Privacy & AdBlock" },
  { id: "passwords", label: "Passwords & Passkeys" },
  { id: "extensions", label: "Chrome Extensions" },
  { id: "userscripts", label: "Userscripts (.user.js)" },
  { id: "search", label: "Search Engines" },
  { id: "importer", label: "Browser Importer" },
  { id: "shortcuts", label: "Keyboard Shortcuts" },
  { id: "agent", label: "AI Agent (MCP)" },
];

export const SettingsModal: React.FC<SettingsModalProps> = ({
  open,
  section,
  activeSpace,
  onSelectSection,
  onUpdateSpaceEnv,
  onClose,
}) => {
  const [subInput, setSubInput] = useState("");
  const [importedCount, setImportedCount] = useState<number | null>(null);
  const [userscriptInput, setUserscriptInput] = useState("");
  const [userscriptStatus, setUserscriptStatus] = useState<string | null>(null);

  if (!open) return null;

  const patchEnv = (partial: Partial<SpaceEnvironmentView>) => {
    const next = { ...activeSpace.env, ...partial };
    onUpdateSpaceEnv(activeSpace.id, next);
    window.linoHost?.updateSpaceEnv(activeSpace.id, JSON.stringify(next));
  };

  return (
    <div
      className="fixed inset-0 z-50 bg-black/60 flex items-center justify-center p-6"
      onClick={onClose}
    >
      <div
        className="w-full max-w-4xl h-[580px] rounded-2xl bg-neutral-900 border border-neutral-700 shadow-2xl flex overflow-hidden"
        onClick={(e) => e.stopPropagation()}
      >
        <nav className="w-56 bg-neutral-950/70 border-r border-neutral-800 p-3 space-y-1 overflow-y-auto">
          <div className="text-xs font-semibold text-neutral-400 px-2 py-1.5">Lino Windows Settings</div>
          {SECTIONS.map((item) => (
            <button
              key={item.id}
              onClick={() => onSelectSection(item.id)}
              className={`w-full text-left px-2.5 py-2 rounded-lg text-xs ${
                section === item.id
                  ? "bg-neutral-800 text-white font-medium"
                  : "text-neutral-400 hover:bg-neutral-800/50"
              }`}
            >
              {item.label}
            </button>
          ))}
        </nav>

        <div className="flex-1 p-5 overflow-y-auto text-xs space-y-4">
          <div className="flex items-center justify-between border-b border-neutral-800 pb-3">
            <h2 className="text-sm font-semibold text-white">
              {SECTIONS.find((s) => s.id === section)?.label}
            </h2>
            <button onClick={onClose} className="text-neutral-400 hover:text-white">
              ✕
            </button>
          </div>

          {section === "general" && (
            <div className="space-y-3 text-neutral-300">
              <div>Version: <strong className="text-white">1.7.7 (Windows x64 · Chromium 159 / CEF 8154)</strong></div>
              <div>Default Browser: Registered under <code>HKCU\Software\Clients\StartMenuInternet\LinoBrowser</code></div>
              <div>Auto-Update Channel: GitHub Releases EdDSA-verified manifest (<code>appcast-win.json</code>)</div>
              <div>Languages: English / 简体中文（1,297 synced strings）</div>
            </div>
          )}

          {section === "spaces" && (
            <div className="space-y-3.5 text-neutral-300">
              <div className="flex items-center justify-between">
                <span>Active Space</span>
                <strong className="text-white">{activeSpace.emoji} {activeSpace.name}</strong>
              </div>

              <div className="flex items-center justify-between rounded-lg bg-neutral-950/80 border border-neutral-800 px-3 py-2">
                <div>
                  <div className="text-neutral-200 font-medium">Kernel Fingerprint Seed</div>
                  <code className="text-[11px] text-emerald-300">{activeSpace.env.fpSeedHex}</code>
                </div>
                <button
                  onClick={() => {
                    const raw = window.linoHost?.rotateFpSeed?.();
                    const num = raw ? Number(raw) : Math.floor(Math.random() * 0xffffffff) >>> 0;
                    const hex = `0x${(num >>> 0).toString(16).padStart(8, "0")}`;
                    patchEnv({ fpSeedHex: hex });
                  }}
                  className="px-2.5 py-1.5 rounded-lg bg-neutral-800 hover:bg-neutral-700 text-sky-300 border border-neutral-700 font-medium"
                >
                  ↻ Rotate Identity Seed
                </button>
              </div>

              <label className="flex items-center justify-between cursor-pointer">
                <span>14-Dimension C++ Kernel Anti-Detect Isolation (Zero JS Hooks)</span>
                <input
                  type="checkbox"
                  checked={activeSpace.env.isIsolationEnabled}
                  onChange={(e) => patchEnv({ isIsolationEnabled: e.target.checked })}
                />
              </label>

              <div className="space-y-1">
                <div className="text-neutral-400">Coherent Windows Hardware Preset (WebGL + WebGPU + Screen + OS Font Gen)</div>
                <select
                  value={activeSpace.env.devicePresetId}
                  onChange={(e) => patchEnv({ devicePresetId: e.target.value })}
                  className="w-full rounded-lg bg-neutral-800 border border-neutral-700 px-2.5 py-1.5 text-xs text-white"
                >
                  {WINDOWS_DEVICE_PRESETS.map((p) => (
                    <option key={p.id} value={p.id}>
                      {p.displayName} · WebGPU({p.webgpuArch})
                    </option>
                  ))}
                </select>
              </div>

              <div className="flex items-center justify-between">
                <span>WebGPU (navigator.gpu) Policy</span>
                <select
                  value={activeSpace.env.webgpuMode}
                  onChange={(e) =>
                    patchEnv({ webgpuMode: e.target.value as SpaceEnvironmentView["webgpuMode"] })
                  }
                  className="rounded-lg bg-neutral-800 border border-neutral-700 px-2 py-1 text-xs text-white"
                >
                  <option value="matchPreset">Match WebGL Hardware 1:1 (Recommended)</option>
                  <option value="disabled">Strict Disable (null adapter)</option>
                </select>
              </div>

              <label className="flex items-center justify-between cursor-pointer">
                <span>DirectWrite OS-Gen &amp; Regional Font Isolation (Win10/Win11 + CJK Separation)</span>
                <input
                  type="checkbox"
                  checked={activeSpace.env.fontIsolationEnabled}
                  onChange={(e) => patchEnv({ fontIsolationEnabled: e.target.checked })}
                />
              </label>

              <label className="flex items-center justify-between cursor-pointer">
                <span>DOMRect / ClientRects &amp; TextMetrics Invariant-Safe Subpixel Farbling</span>
                <input
                  type="checkbox"
                  checked={activeSpace.env.clientRectsFarblingEnabled}
                  onChange={(e) => patchEnv({ clientRectsFarblingEnabled: e.target.checked })}
                />
              </label>

              <label className="flex items-center justify-between cursor-pointer">
                <span>Screen, Taskbar AvailHeight &amp; CSS @media Coherent Spoofing</span>
                <input
                  type="checkbox"
                  checked={activeSpace.env.screenIsolationEnabled}
                  onChange={(e) => patchEnv({ screenIsolationEnabled: e.target.checked })}
                />
              </label>

              <label className="flex items-center justify-between cursor-pointer">
                <span>Virtual MediaDevices Topology &amp; Locale-Matched SAPI Speech Voices</span>
                <input
                  type="checkbox"
                  checked={activeSpace.env.mediaDevicesSpoofEnabled}
                  onChange={(e) =>
                    patchEnv({
                      mediaDevicesSpoofEnabled: e.target.checked,
                      speechVoicesIsolationEnabled: e.target.checked,
                    })
                  }
                />
              </label>

              <label className="flex items-center justify-between cursor-pointer">
                <span>WebRTC IP Leak Guard (disable_non_proxied_udp)</span>
                <input
                  type="checkbox"
                  checked={activeSpace.env.preventWebRTCLeak}
                  onChange={(e) => patchEnv({ preventWebRTCLeak: e.target.checked })}
                />
              </label>

              <div className="text-neutral-400">
                Timezone / Locale: {activeSpace.env.timezoneLabel} · {activeSpace.env.languageLabel}
              </div>
            </div>
          )}

          {section === "proxies" && (
            <div className="space-y-3 text-neutral-300">
              <div>Engine: Embedded <code className="text-emerald-300">sing-box.exe</code> (with_quic, with_utls, with_clash_api)</div>
              <div>Current Space Proxy: <strong className="text-white">{activeSpace.env.proxyLabel}</strong></div>
              <div>Fail-Closed Protection: Active (routes to 127.0.0.1:1 if sidecar stops)</div>

              <div className="pt-2 space-y-2 border-t border-neutral-800">
                <div className="text-neutral-400">Bulk Import Proxy Links / Base64 Subscription (vless / vmess / trojan / ss / hy2 / tuic)</div>
                <textarea
                  rows={4}
                  value={subInput}
                  onChange={(e) => setSubInput(e.target.value)}
                  placeholder="vless://... or base64 subscription payload"
                  className="w-full rounded-lg bg-neutral-950 border border-neutral-700 p-2 font-mono text-[11px] text-neutral-200 outline-none"
                />
                <div className="flex items-center gap-3">
                  <button
                    onClick={() => {
                      const lines = subInput.trim().split(/\r?\n/).filter(Boolean);
                      setImportedCount(lines.length);
                    }}
                    className="px-3 py-1.5 rounded-lg bg-emerald-600 hover:bg-emerald-500 text-white font-medium"
                  >
                    Parse &amp; Import Nodes
                  </button>
                  {importedCount !== null && (
                    <span className="text-emerald-300">Queued {importedCount} line(s) for sing-box parser</span>
                  )}
                </div>
              </div>
            </div>
          )}

          {section === "privacy" && (
            <div className="space-y-2 text-neutral-300">
              <div>AdBlock Engine: <code className="text-emerald-300">adblock-rust</code> (Ads / Privacy / Regional / Annoyances) + Scriptlets &amp; Extended CSS</div>
              <div>Link Tracking Sanitizer: {activeSpace.privacy.blockThirdPartyTrackers ? "Enabled" : "Disabled"}</div>
              <div>Global Privacy Control (Sec-GPC: 1): Enabled</div>
              <div>Cookies Policy: <code className="text-sky-300">{activeSpace.privacy.cookiesPolicy}</code></div>
            </div>
          )}

          {section === "passwords" && (
            <div className="space-y-2.5 text-neutral-300">
              <div>Vault Storage: Windows DPAPI (<code>CryptProtectData</code>) encrypted SQLite scoped to current user</div>
              <div>Autofill Engine: Embedded <code>duckduckgo-autofill.js</code> (804 KB synced from macOS Lino)</div>
              <div>Hybrid Passkey (QR / BLE): Integrated cross-platform Rust <code>lino-cable</code> (WinRT BLE via <code>btleplug</code>)</div>
              <div>CSV Transfer: Supports Chrome, Edge, Safari, Bitwarden, and 1Password CSV import/export</div>
            </div>
          )}

          {section === "extensions" && (
            <div className="space-y-2 text-neutral-300">
              <div>Runtime: CEF Chrome Runtime (Per-Space isolated MV3 ExtensionSystem)</div>
              <div>Storage Directory: <code>%LOCALAPPDATA%\Lino\Spaces\{activeSpace.id}\Extensions</code></div>
            </div>
          )}

          {section === "userscripts" && (
            <div className="space-y-3 text-neutral-300">
              <div>Supports Greasemonkey / Tampermonkey <code>// ==UserScript==</code> headers with <code>GM_getValue/setValue/addStyle/xmlhttpRequest</code>.</div>
              <textarea
                rows={4}
                value={userscriptInput}
                onChange={(e) => setUserscriptInput(e.target.value)}
                placeholder="// ==UserScript==&#10;// @name Example&#10;// @match https://example.com/*&#10;// ==/UserScript=="
                className="w-full rounded-lg bg-neutral-950 border border-neutral-700 p-2 font-mono text-[11px] text-neutral-200 outline-none"
              />
              <div className="flex items-center gap-3">
                <button
                  onClick={() => {
                    const ok = userscriptInput.includes("// ==UserScript==") && userscriptInput.includes("// ==/UserScript==");
                    setUserscriptStatus(ok ? "Valid userscript header detected — ready to install" : "Missing // ==UserScript== header");
                  }}
                  className="px-3 py-1.5 rounded-lg bg-sky-600 hover:bg-sky-500 text-white font-medium"
                >
                  Validate &amp; Install Script
                </button>
                {userscriptStatus && <span className="text-sky-300">{userscriptStatus}</span>}
              </div>
            </div>
          )}

          {section === "search" && (
            <div className="space-y-2 text-neutral-300">
              <div>Built-in Engines (with synced capsule icons):</div>
              <div className="grid grid-cols-2 gap-1.5 font-mono text-[11px]">
                <div>@g — Google</div>
                <div>@b — Bing</div>
                <div>@ddg — DuckDuckGo</div>
                <div>@k — Kagi</div>
                <div>@p — Perplexity</div>
                <div>@c — Claude</div>
                <div>@gpt — ChatGPT</div>
                <div>@gem — Gemini</div>
                <div>@grok — Grok</div>
                <div>@r / @x — Reddit / X</div>
              </div>
            </div>
          )}

          {section === "importer" && (
            <div className="space-y-2.5 text-neutral-300">
              <div>Auto-detects Windows profiles under <code>%LOCALAPPDATA%</code> and <code>%APPDATA%</code>:</div>
              <ul className="list-disc pl-5 space-y-1">
                <li>Google Chrome (Bookmarks JSON + History SQLite snapshot copy)</li>
                <li>Microsoft Edge (Bookmarks JSON + History SQLite snapshot copy)</li>
                <li>Brave Browser (Bookmarks JSON + History SQLite)</li>
                <li>Mozilla Firefox (<code>places.sqlite</code>)</li>
                <li>Netscape Bookmarks HTML (<code>bookmarks.html</code> for Pinned Folders)</li>
              </ul>
            </div>
          )}

          {section === "shortcuts" && (
            <div className="grid grid-cols-2 gap-2 text-neutral-300 font-mono text-[11px]">
              <div>Ctrl + L — Omnibox Launcher</div>
              <div>Ctrl + T — New Tab</div>
              <div>Ctrl + W — Close Tab</div>
              <div>Ctrl + Shift + T — Reopen Closed Tab</div>
              <div>Ctrl + F — Find in Page</div>
              <div>Ctrl + B — Toggle Sidebar</div>
              <div>Ctrl + + / - / 0 — Page Zoom</div>
              <div>F12 / Ctrl+Shift+I — DevTools</div>
            </div>
          )}

          {section === "agent" && (
            <div className="space-y-2.5 text-neutral-300">
              <div>CLI &amp; MCP Control Plane: <code className="text-sky-300">lino-agent.exe v3.0</code> (protocol 3 · 21 domains / all 19 features · v2.2 compatible)</div>
              <div>Structured AI Invocation: <code>lino-agent call &lt;domain.action&gt; &apos;&#123;...&#125;&apos;</code> / <code>lino-agent schema</code></div>
              <div>IPC Endpoint: <code>\\.\pipe\lino-agent</code> (current-user DACL) + offline <code>--local</code> mode</div>
              <div>Setup Command: <code>lino-agent.exe setup</code></div>
            </div>
          )}
        </div>
      </div>
    </div>
  );
};
