import assert from "node:assert/strict";
import test from "node:test";
import { Translator, WINDOWS_DEVICE_PRESETS } from "./i18n.ts";
import { createInitialState, shellReducer } from "./store.ts";

test("shellReducer switches spaces, freezes/unfreezes tabs, updates space env, and clears split on close", () => {
  let state = createInitialState();
  const initialTabId = state.activeTabId!;

  state = shellReducer(state, { type: "setTabFrozen", tabId: initialTabId, frozen: true });
  assert.equal(state.tabs[0].isFrozen, true);

  state = shellReducer(state, { type: "activateTab", tabId: initialTabId });
  assert.equal(state.tabs[0].isFrozen, false);

  state = shellReducer(state, {
    type: "updateTabMeta",
    tabId: initialTabId,
    title: "Updated Title",
    url: "https://example.com",
  });
  assert.equal(state.tabs[0].title, "Updated Title");
  assert.equal(state.tabs[0].url, "https://example.com");

  const space = state.spaces[0];
  state = shellReducer(state, {
    type: "updateSpaceEnv",
    spaceId: space.id,
    env: { ...space.env, devicePresetId: WINDOWS_DEVICE_PRESETS[2].id, fontIsolationEnabled: false },
  });
  assert.equal(state.spaces[0].env.devicePresetId, WINDOWS_DEVICE_PRESETS[2].id);
  assert.equal(state.spaces[0].env.fontIsolationEnabled, false);

  state = shellReducer(state, {
    type: "rotateSpaceFpSeed",
    spaceId: space.id,
    newSeedHex: "0xcafebabe",
  });
  assert.equal(state.spaces[0].env.fpSeedHex, "0xcafebabe");

  state = shellReducer(state, { type: "toggleSplit", tabId: initialTabId });
  assert.equal(state.splitTabId, initialTabId);

  state = shellReducer(state, { type: "closeTab", tabId: initialTabId });
  assert.equal(state.splitTabId, null);
  assert.equal(state.activeTabId, null);
});

test("Translator resolves localized strings and falls back gracefully", () => {
  const tr = new Translator({ Settings: "设置" });
  assert.equal(tr.t("Settings"), "设置");
  assert.equal(tr.t("UnknownKey", "Default"), "Default");
});

test("applySpaceHotEvent hot-creates, hot-updates, and hot-deletes Spaces with cascading tab cleanup", () => {
  let state = createInitialState();
  const baseSpace = state.spaces[0];
  const hotSpace = {
    ...baseSpace,
    id: "space-hot-live",
    name: "Hot Live Space",
    emoji: "⚡",
  };

  // Hot-create
  state = shellReducer(state, {
    type: "applySpaceHotEvent",
    event: { type: "created", seq: 1, space: hotSpace },
  });
  assert.equal(state.activeSpaceId, "space-hot-live");
  assert.equal(state.spaces.length, 3);

  // Open a tab inside the hot-created Space
  state = shellReducer(state, {
    type: "openTab",
    tab: {
      id: "tab-hot-1",
      spaceId: "space-hot-live",
      url: "https://thelino.org",
      title: "Hot Tab",
      type: "normal",
      sortOrder: 1,
      isFrozen: false,
      isAgentLeased: false,
    },
  });
  assert.equal(state.tabs.some((t) => t.id === "tab-hot-1"), true);

  // Hot-update name
  state = shellReducer(state, {
    type: "applySpaceHotEvent",
    event: { type: "updated", seq: 2, space: { ...hotSpace, name: "Renamed Live Space" } },
  });
  assert.equal(state.spaces.find((s) => s.id === "space-hot-live")?.name, "Renamed Live Space");

  // Hot-delete must cascade-remove its tabs and cleanly switch activeSpaceId
  state = shellReducer(state, {
    type: "applySpaceHotEvent",
    event: { type: "deleted", seq: 3, spaceId: "space-hot-live" },
  });
  assert.equal(state.spaces.some((s) => s.id === "space-hot-live"), false);
  assert.equal(state.tabs.some((t) => t.spaceId === "space-hot-live"), false);
  assert.notEqual(state.activeSpaceId, "space-hot-live");
});
