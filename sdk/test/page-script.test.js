import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import vm from "node:vm";

// Runs the script DockPanda injects into every page (crates/dockpanda-api/src/bridge/page.js)
// in a fake window: the call leaves as a dockpanda-bridge: URL, the host answers through __dockpandaReply.
const source = readFileSync(new URL("../../crates/dockpanda-api/src/bridge/page.js", import.meta.url), "utf8")
  .replace('"__NONCE__"', '"secret"').replace('"__VERSION__"', '"9.9.9"');

function page({ top = true } = {}) {
  const opened = [];
  const window = { open: (url, target, features) => { opened.push({ url, target, features }); return null; } };
  window.top = top ? window : {};
  vm.runInNewContext(source, { window, Object, Promise, Error, JSON, encodeURIComponent, setTimeout, clearTimeout, String });
  return { window, opened };
}

test("the page gets a frozen window.dockpanda that sends calls and resolves from the host's reply", async () => {
  const { window, opened } = page();
  assert.equal(window.dockpanda.available, true);
  assert.equal(window.dockpanda.version, "9.9.9");
  assert.ok(Object.isFrozen(window.dockpanda));
  const pending = window.dockpanda.call("shortcuts.update", { path: { id: "a b" }, body: { name: "A & B" } });
  assert.equal(opened.length, 1);
  assert.equal(opened[0].features, "noopener");
  const url = new URL(opened[0].url.replace("dockpanda-bridge:", "http://bridge/"));
  assert.equal(url.searchParams.get("n"), "secret");
  assert.equal(url.searchParams.get("op"), "shortcuts.update");
  assert.deepEqual(JSON.parse(url.searchParams.get("a")), { path: { id: "a b" }, body: { name: "A & B" } });
  window.__dockpandaReply(Number(url.searchParams.get("i")), true, { ok: 1 });
  assert.deepEqual(await pending, { ok: 1 });
});

test("an error reply rejects with the code, status and details", async () => {
  const { window, opened } = page();
  const pending = window.dockpanda.call("installedApps.launch", { path: { id: "x" } });
  const id = Number(new URL(opened[0].url.replace("dockpanda-bridge:", "http://bridge/")).searchParams.get("i"));
  window.__dockpandaReply(id, false, { code: "permission_denied", message: "no", status: 403 });
  await assert.rejects(pending, error => error.code === "permission_denied" && error.status === 403 && error.message === "no");
  window.__dockpandaReply(id, true, {}); // a late or repeated reply is ignored
});

test("a frame inside the page gets no bridge", () => {
  const { window } = page({ top: false });
  assert.equal(window.dockpanda, undefined);
});
