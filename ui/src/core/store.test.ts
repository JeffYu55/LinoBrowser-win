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
