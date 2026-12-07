import test from "node:test";
import assert from "node:assert/strict";
import { DockPanda, DockPandaClient } from "../src/index.js";

/** A bridge that records every call and answers from `reply`. */
function fakeBridge(reply = () => ({})) {
  const calls = [];
  return { calls, bridge: { available: true, version: "test", call: async (op, args) => { calls.push({ op, args }); return reply(op, args); } } };
}
const client = (reply) => { const fake = fakeBridge(reply); return { ...fake, dp: new DockPandaClient({ bridge: fake.bridge }) }; };

test("connect returns a client when the page has the bridge, and reports it as available", async () => {
  const { bridge } = fakeBridge();
  const dp = await DockPanda.connect({ scope: { dockpanda: bridge } });
  assert.ok(dp instanceof DockPandaClient);
  assert.equal(dp.available, true);
});

test("outside DockPanda the SDK is unavailable and connect rejects with the unavailable code", async () => {
  assert.equal(DockPanda.available, false);
  await assert.rejects(DockPanda.connect({ scope: {} }), error => error.code === "unavailable");
  await assert.rejects(DockPanda.connect({ scope: { dockpanda: { available: false, call() {} } } }), error => error.code === "unavailable");
  assert.throws(() => DockPandaClient.fromWindow({}), error => error.code === "unavailable");
  assert.throws(() => new DockPandaClient({}), TypeError);
});

test("there are no endpoint, token or grant options any more", () => {
  const { dp } = client();
  assert.equal(dp.grants, undefined);
  assert.equal("token" in dp, false);
  assert.equal("baseUrl" in dp, false);
});

test("calls send an operation name with path values and a body", async () => {
  const { dp, calls } = client();
  await dp.open({ url: "https://example.com", profile: "work" });
  await dp.shortcuts.update("s1", { name: "Docs" });
  await dp.shortcuts.remove("s1");
  await dp.shortcuts.open("s1", { profile: "work" });
  await dp.shortcuts.open("s1");
  await dp.shortcuts.removeProfile("s1", "p1");
  assert.deepEqual(calls.map(call => call.op), ["windows.open", "shortcuts.update", "shortcuts.remove", "shortcuts.open", "shortcuts.open", "shortcuts.removeProfile"]);
  assert.deepEqual(calls[0].args, { body: { url: "https://example.com", profile: "work" } });
  assert.deepEqual(calls[1].args, { path: { id: "s1" }, body: { name: "Docs" } });
  assert.deepEqual(calls[2].args, { path: { id: "s1" } });
  assert.deepEqual(calls[3].args, { path: { id: "s1" }, body: { profile: "work" } });
  assert.deepEqual(calls[4].args, { path: { id: "s1" } });
  assert.deepEqual(calls[5].args, { path: { id: "s1", profileId: "p1" } });
});

test("a manifest with its own id field cannot collide with the path value", async () => {
  const { dp, calls } = client();
  await dp.manifest.set("s1", { id: "other", schema: "dockpanda.manifest/v1" });
  assert.deepEqual(calls[0].args, { path: { id: "s1" }, body: { id: "other", schema: "dockpanda.manifest/v1" } });
});

test("panels: open builds the target, actions carry the panel id", async () => {
  const { dp, calls } = client();
  await dp.panels.open({ url: "https://example.com", x: 1, y: 2, width: 3, height: 4 });
  await dp.panels.open({ nativeWindow: "w1", visible: false });
  await dp.panels.navigate("p1", "https://example.org");
  for (const action of ["back", "forward", "reload", "stop", "focus", "hide", "show", "maximize", "freeze", "unfreeze", "close"]) await dp.panels[action]("p1");
  await dp.panels.setLayout({ revision: 1, items: [] });
  assert.deepEqual(calls[0], { op: "panels.open", args: { body: { target: { type: "web", url: "https://example.com" }, x: 1, y: 2, width: 3, height: 4 } } });
  assert.deepEqual(calls[1].args.body, { nativeWindow: "w1", visible: false });
  assert.deepEqual(calls[2], { op: "panels.action", args: { path: { id: "p1" }, body: { action: "navigate", url: "https://example.org" } } });
  assert.deepEqual(calls.slice(3, 14).map(call => call.args.body.action), ["back", "forward", "reload", "stop", "focus", "hide", "show", "maximize", "freeze", "unfreeze", "close"]);
  assert.equal(calls[14].op, "panels.setLayout");
});

test("panels: chrome rides on the open request, only when given", async () => {
  const { dp, calls } = client();
  const chrome = { title: "Notes", buttons: [{ id: "add", label: "Add", icon: "plus" }], theme: "dark", script: "emit('add')" };
  await dp.panels.open({ url: "https://example.com", x: 0, y: 0, width: 400, height: 300, chrome });
  await dp.panels.open({ url: "https://example.org" });
  await dp.panels.open({ nativeWindow: "w1", chrome });
  assert.deepEqual(calls[0].args.body, { target: { type: "web", url: "https://example.com" }, x: 0, y: 0, width: 400, height: 300, chrome });
  assert.deepEqual(calls[1].args.body, { target: { type: "web", url: "https://example.org" } }, "no chrome key without chrome");
  assert.deepEqual(calls[2].args.body, { nativeWindow: "w1", chrome }, "the host refuses chrome on a native panel; the SDK does not guess");
});

test("panels: a gesture is begun and ended through its own operations", async () => {
  const { dp, calls } = client();
  await dp.panels.beginGesture();
  await dp.panels.setLayout({ revision: 2, items: [] });
  await dp.panels.endGesture();
  assert.deepEqual(calls.map(call => call.op), ["panels.beginGesture", "panels.setLayout", "panels.endGesture"]);
  assert.deepEqual(calls[0].args, {});
  assert.deepEqual(calls[2].args, {});
});

test("window controls, theme, settings and installed apps use their operations", async () => {
  const { dp, calls } = client();
  await dp.window.minimize();
  await dp.window.setSize(800, 600);
  await dp.window.setFullscreen(true);
  await dp.theme.set();
  await dp.theme.reset();
  await dp.settings.set({ closeToTray: true });
  await dp.installedApps.list();
  await dp.installedApps.launch("app_0123456789abcdef");
  await dp.windows.listNative("a1");
  assert.deepEqual(calls.map(call => call.op), ["window.action", "window.setSize", "window.setFullscreen", "theme.set", "theme.reset", "settings.set", "installedApps.list", "installedApps.launch", "apps.windows"]);
  assert.deepEqual(calls[1].args, { body: { width: 800, height: 600 } });
  assert.deepEqual(calls[3].args, { body: {} });
  assert.deepEqual(calls[7].args, { path: { id: "app_0123456789abcdef" } });
  assert.deepEqual(calls[8].args, { path: { id: "a1" } });
});

test("errors keep their stable code, status and details", async () => {
  const failing = (code, extra = {}) => client(() => { throw Object.assign(new Error("nope"), { code, ...extra }); }).dp;
  await assert.rejects(failing("permission_denied", { status: 403 }).profiles.list(), error => error.code === "permission_denied" && error.status === 403);
    await assert.rejects(failing("invalid_manifest", { details: [{ pointer: "/a", message: "bad" }] }).manifest.validate({}), error => error.details[0].pointer === "/a");
  const plain = client(() => { throw new Error("boom"); }).dp;
  await assert.rejects(plain.profiles.list(), error => error.code === "request_failed");
});

test("events long-poll and resume from the last event id", async () => {
  const batches = [{ events: [{ id: "e1", type: "window.state" }, { id: "e2", type: "panel.title" }] }, { events: [{ id: "e3", type: "panel.closed" }] }];
  const controller = new AbortController();
  const { dp, calls } = client(() => batches.shift() ?? { events: [] });
  const seen = [];
  for await (const event of dp.events.subscribe({ signal: controller.signal })) {
    seen.push(event.id);
    if (event.id === "e3") controller.abort();
  }
  assert.deepEqual(seen, ["e1", "e2", "e3"]);
  assert.equal(calls[0].args.body.lastEventId, undefined);
  assert.equal(calls[1].args.body.lastEventId, "e2");
  assert.equal(calls[0].op, "events.poll");
});

test("network.get reads the connection state and onChange reports only network changes until stopped", async () => {
  const polls = [
    { events: [{ id: "e1", type: "window.state", payload: {} }, { id: "e2", type: "network.changed", payload: { state: "connecting", online: false, hint: "Check your VPN connection or the server." } }] },
    { events: [{ id: "e3", type: "network.changed", payload: { state: "online", online: true, hint: "" } }] },
  ];
  const { dp, calls } = client((op) => (op === "network.get" ? { state: "online", online: true, hint: "" } : polls.shift() ?? { events: [] }));
  assert.deepEqual(await dp.network.get(), { state: "online", online: true, hint: "" });
  const seen = [];
  let stop;
  await new Promise((resolve) => {
    stop = dp.network.onChange((change) => { seen.push(change.state); if (seen.length === 2) resolve(); });
  });
  stop();
  assert.deepEqual(seen, ["connecting", "online"]);
  assert.equal(calls[0].op, "network.get");
  assert.equal(typeof DockPanda.online, "boolean");
});
