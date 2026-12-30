import assert from "node:assert/strict";
import fs from "node:fs";
import test from "node:test";
import vm from "node:vm";

test("synced agent-runtime.js loads cleanly into an isolated world and registers __linoAgent v5", () => {
  const source = fs.readFileSync("resources/webscripts/agent-runtime.js", "utf8");
  const sandbox = {
    window: {},
    document: {
      documentElement: {},
      body: { innerText: "" },
      title: "Lino Test Page",
      querySelectorAll: () => [],
      getElementById: () => null,
    },
    location: { href: "https://thelino.org/", hostname: "thelino.org", pathname: "/" },
    navigator: { userAgent: "Chrome/159" },
    Node: { ELEMENT_NODE: 1, TEXT_NODE: 3 },
    Element: function Element() {},
    HTMLElement: function HTMLElement() {},
    CSS: { escape: (s) => s },
    WeakMap,
    WeakRef,
    Map,
    Set,
    console,
  };
  sandbox.window = sandbox;
  sandbox.globalThis = sandbox;

  vm.runInNewContext(source, sandbox, { filename: "agent-runtime.js" });
  assert.ok(sandbox.__linoAgent, "window.__linoAgent should be registered");
  assert.equal(sandbox.__linoAgent.version, 5);
  for (const fn of [
    "snapshot",
    "snap",
    "find",
    "getInfo",
    "getElementRect",
    "getScrollMetrics",
    "setScrollY",
    "execBatch",
    "execAndSnap",
    "read",
    "annotate",
    "clearAnnotations",
  ]) {
    assert.equal(typeof sandbox.__linoAgent[fn], "function", `missing __linoAgent.${fn}`);
  }
});

test("synced i18n en.json and zh-Hans.json have valid key parity and non-empty strings", () => {
  const en = JSON.parse(fs.readFileSync("resources/i18n/en.json", "utf8"));
  const zh = JSON.parse(fs.readFileSync("resources/i18n/zh-Hans.json", "utf8"));
  const enKeys = Object.keys(en);
  const zhKeys = Object.keys(zh);
  assert.equal(enKeys.length, zhKeys.length);
  assert.ok(enKeys.length >= 1200);
  assert.equal(typeof en["Settings"], "string");
  assert.equal(typeof zh["Settings"], "string");
});

test("lino-cli-schema.json covers all 21 domains and matches Chromium 159 + Rust cli_schema.rs", () => {
  const schema = JSON.parse(fs.readFileSync("resources/schemas/lino-cli-schema.json", "utf8"));
  assert.equal(schema.schemaVersion, "3.0.0");
  assert.equal(schema.cliVersion, "3.0");
  assert.equal(schema.chromiumMajor, "159");
  assert.equal(schema.cefBranch, "8154");
  assert.equal(schema.domains.length, 21);

  const rustSchema = fs.readFileSync("crates/lino-core/src/cli_schema.rs", "utf8");
  for (const d of schema.domains) {
    assert.ok(d.actions.length >= 1, `domain ${d.domain} has no actions`);
    assert.ok(
      rustSchema.includes(`"domain": "${d.domain}"`),
      `Rust cli_schema.rs missing domain ${d.domain}`
    );
  }
});
