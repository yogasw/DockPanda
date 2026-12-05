import test from "node:test";
import assert from "node:assert/strict";
import { DockPanda, DockPandaClient } from "../src/index.js";

test("sends bearer token and JSON to the open endpoint", async () => {
  let request;
  const client = new DockPandaClient({ token: "local-secret", fetch: async (url, init) => {
    request = { url, init };
    return new Response(JSON.stringify({ windowId: "win-1", profile: "default" }), { status: 201 });
  }});
  assert.deepEqual(await client.open({ url: "https://example.com" }), { windowId: "win-1", profile: "default" });
  assert.equal(request.url, "http://127.0.0.1:19340/v1/windows");
  assert.equal(request.init.headers.Authorization, "Bearer local-secret");
  assert.equal(JSON.parse(request.init.body).url, "https://example.com");
});

test("surfaces stable API error codes", async () => {
  const client = new DockPandaClient({ token: "t", fetch: async () => new Response(JSON.stringify({ error: { code: "profile_not_found", message: "missing" } }), { status: 404 }) });
  await assert.rejects(client.open({ url: "https://example.com", profile: "gone" }), error => error.code === "profile_not_found" && error.status === 404);
});

test("reads events across chunk boundaries and supplies the last event ID", async () => {
  const encoder = new TextEncoder();
  const chunks = ["data: {\"id\":", "\"three\"}\r\n\r\n"];
  const dockpanda = new DockPandaClient({
    token: "token",
    fetch: async (url, options) => {
      assert.match(url, /\/events$/);
      assert.equal(options.headers["Last-Event-ID"], "two");
      return new Response(new ReadableStream({
        start(controller) {
          for (const chunk of chunks) controller.enqueue(encoder.encode(chunk));
          controller.close();
        },
      }));
    },
  });
  const events = [];
  for await (const event of dockpanda.events.subscribe({ lastEventId: "two" })) events.push(event);
  assert.deepEqual(events, [{ id: "three" }]);
});

test("lists and revokes grants with the master token", async () => {
  const requests = [];
  const client = new DockPandaClient({ token: "t", fetch: async (url, init) => {
    requests.push({ url, method: init.method ?? "GET" });
    return init.method === "DELETE" ? new Response(null, { status: 204 }) : new Response(JSON.stringify({ grants: [] }), { status: 200 });
  }});
  assert.deepEqual(await client.grants.list(), { grants: [] });
  assert.equal(await client.grants.revoke("https://app.example.com"), undefined);
  assert.deepEqual(requests, [
    { url: "http://127.0.0.1:19340/v1/grants", method: "GET" },
    { url: "http://127.0.0.1:19340/v1/grants?origin=https%3A%2F%2Fapp.example.com", method: "DELETE" },
  ]);
});

function recordingClient(response = { panelId: "p1" }, status = 200) {
  const requests = [];
  const client = new DockPandaClient({ token: "t", fetch: async (url, init) => {
    requests.push({ url, init, body: init.body ? JSON.parse(init.body) : undefined });
    return new Response(JSON.stringify(response), { status });
  }});
  return { client, requests };
}

test("panels.open posts a web target with only the options that were given", async () => {
  const { client, requests } = recordingClient();
  await client.panels.open({ url: "https://example.com" });
  assert.equal(requests[0].url, "http://127.0.0.1:19340/v1/panels");
  assert.equal(requests[0].init.method, "POST");
  assert.deepEqual(requests[0].body, { target: { type: "web", url: "https://example.com" } });
  await client.panels.open({ url: "https://example.com", profile: "work", x: 10, y: 20, width: 640, height: 480, visible: false });
  assert.deepEqual(requests[1].body, {
    target: { type: "web", url: "https://example.com" },
    profile: "work", x: 10, y: 20, width: 640, height: 480, visible: false,
  });
});

test("panels.navigate sends the navigate action with the URL", async () => {
  const { client, requests } = recordingClient();
  await client.panels.navigate("panel 1", "https://docs.example.com/a");
  assert.equal(requests[0].url, "http://127.0.0.1:19340/v1/panels/panel%201/actions");
  assert.deepEqual(requests[0].body, { action: "navigate", url: "https://docs.example.com/a" });
});

test("panels.back, forward, reload and stop send their actions", async () => {
  const { client, requests } = recordingClient();
  for (const action of ["back", "forward", "reload", "stop"]) await client.panels[action]("p1");
  assert.deepEqual(requests.map(request => request.body), [
    { action: "back" }, { action: "forward" }, { action: "reload" }, { action: "stop" },
  ]);
  assert.ok(requests.every(request => request.url.endsWith("/panels/p1/actions")));
});

test("fromWindow uses the injected bridge and fails without it", async () => {
  const bridge = { endpoint: "http://127.0.0.1:19340/v1/", token: "bridge-token", version: "0.2.0" };
  let request;
  const client = DockPandaClient.fromWindow({ __DOCKPANDA__: bridge }, { fetch: async (url, init) => {
    request = { url, init };
    return new Response("[]", { status: 200 });
  }});
  await client.panels.list();
  assert.equal(request.url, "http://127.0.0.1:19340/v1/panels");
  assert.equal(request.init.headers.Authorization, "Bearer bridge-token");
  assert.throws(() => DockPandaClient.fromWindow({}), /bridge is not available/);
  assert.throws(() => DockPandaClient.fromWindow({ __DOCKPANDA__: { endpoint: "x" } }), /bridge is not available/);
});

test("the default fetch is not called with the client as this", async () => {
  const original = globalThis.fetch;
  let receiver;
  globalThis.fetch = function () {
    receiver = this;
    return Promise.resolve(new Response("[]", { status: 200 }));
  };
  try {
    await new DockPandaClient({ token: "t" }).panels.list();
  } finally {
    globalThis.fetch = original;
  }
  assert.equal(receiver, globalThis);
});

test("delivers the browser events with their payloads", async () => {
  const encoder = new TextEncoder();
  const events = [
    { id: "1", type: "panel.navigated", timestamp: 1, profileId: "p", panelId: "a", payload: { url: "https://example.com/" } },
    { id: "2", type: "panel.title", timestamp: 2, profileId: "p", panelId: "a", payload: { title: "Example" } },
    { id: "3", type: "panel.newWindow", timestamp: 3, profileId: "p", panelId: "a", payload: { url: "https://example.com/b", disposition: "tab" } },
  ];
  const client = new DockPandaClient({ token: "t", fetch: async () => new Response(new ReadableStream({
    start(controller) {
      for (const event of events) controller.enqueue(encoder.encode(`id: ${event.id}\nevent: ${event.type}\ndata: ${JSON.stringify(event)}\n\n`));
      controller.close();
    },
  }))});
  const seen = [];
  for await (const event of client.events.subscribe()) seen.push(event);
  assert.deepEqual(seen.map(event => event.type), ["panel.navigated", "panel.title", "panel.newWindow"]);
  assert.equal(seen[2].payload.disposition, "tab");
  assert.equal(seen[1].payload.title, "Example");
});

test("delivers badge, notification, fullscreen and capability events", async () => {
  const encoder = new TextEncoder();
  const events = [
    { id: "1", type: "panel.badge", timestamp: 1, profileId: "p", panelId: "a", payload: { count: 3 } },
    { id: "2", type: "panel.notification", timestamp: 2, profileId: "p", panelId: "a", payload: { title: "New DM", body: "Hello" } },
    { id: "3", type: "window.fullscreen", timestamp: 3, payload: { enabled: true } },
    { id: "4", type: "capabilities.changed", timestamp: 4, payload: { reason: "extensions loaded" } },
  ];
  const client = new DockPandaClient({ token: "t", fetch: async () => new Response(new ReadableStream({
    start(controller) {
      for (const event of events) controller.enqueue(encoder.encode(`id: ${event.id}\nevent: ${event.type}\ndata: ${JSON.stringify(event)}\n\n`));
      controller.close();
    },
  }))});
  const seen = [];
  for await (const event of client.events.subscribe()) seen.push(event);
  assert.deepEqual(seen, events);
  assert.equal("panelId" in seen[2], false);
});

test("shortcuts can be created as dashboard shortcuts", async () => {
  const { client, requests } = recordingClient({ id: "s1", dashboard: true }, 201);
  await client.shortcuts.create({ name: "Office", url: "https://wick.example.com", dashboard: true });
  assert.deepEqual(requests[0].body, { name: "Office", url: "https://wick.example.com", dashboard: true });
});

test("inspects a site through POST /apps/inspect", async () => {
  let request;
  const found = { url: "https://example.com/", name: "Example", shortName: null, startUrl: "https://example.com/", scope: null, display: "standalone", themeColor: "#336699", backgroundColor: null, icon: "data:image/png;base64,AA==", hasManifest: true };
  const client = new DockPandaClient({ token: "t", fetch: async (url, init) => {
    request = { url, init };
    return new Response(JSON.stringify(found), { status: 200 });
  }});
  assert.deepEqual(await client.apps.inspect("https://example.com"), found);
  assert.equal(request.url, "http://127.0.0.1:19340/v1/apps/inspect");
  assert.equal(request.init.method, "POST");
  assert.deepEqual(JSON.parse(request.init.body), { url: "https://example.com" });
});

test("surfaces fetch_failed from inspect", async () => {
  const client = new DockPandaClient({ token: "t", fetch: async () => new Response(JSON.stringify({ error: { code: "fetch_failed", message: "timed out" } }), { status: 502 }) });
  await assert.rejects(client.apps.inspect("https://down.example.com"), (error) => error.code === "fetch_failed" && error.status === 502);
});

test("sends the installed-app fields when creating and clearing them on update", async () => {
  const sent = [];
  const client = new DockPandaClient({ token: "t", fetch: async (url, init) => {
    sent.push({ url, method: init.method, body: JSON.parse(init.body) });
    return new Response("{}", { status: 200 });
  }});
  await client.shortcuts.create({ name: "Mail", url: "https://mail.example.com", icon: "data:image/png;base64,AA==", themeColor: "#fff", standalone: true, showAddressBar: true, isolated: true });
  await client.shortcuts.update("abc", { icon: null, themeColor: null, standalone: false, showAddressBar: false, profile: "work" });
  assert.deepEqual(sent[0].body, { name: "Mail", url: "https://mail.example.com", icon: "data:image/png;base64,AA==", themeColor: "#fff", standalone: true, showAddressBar: true, isolated: true });
  assert.equal(sent[1].url, "http://127.0.0.1:19340/v1/shortcuts/abc");
  assert.deepEqual(sent[1].body, { icon: null, themeColor: null, standalone: false, showAddressBar: false, profile: "work" });
});

test("panels.open with nativeWindow posts the window id and only the given placement", async () => {
  const { client, requests } = recordingClient({ panelId: "native-1", kind: "native" });
  await client.panels.open({ nativeWindow: "4242", x: 10, y: 20, width: 640, height: 480 });
  assert.equal(requests[0].url, "http://127.0.0.1:19340/v1/panels");
  assert.deepEqual(requests[0].body, { nativeWindow: "4242", x: 10, y: 20, width: 640, height: 480 });
  await client.panels.open({ nativeWindow: "7" });
  assert.deepEqual(requests[1].body, { nativeWindow: "7" });
});

test("apps.list and windows.listNative read the running apps and their windows", async () => {
  const { client, requests } = recordingClient([]);
  await client.apps.list();
  await client.windows.listNative("app 1");
  assert.equal(requests[0].url, "http://127.0.0.1:19340/v1/apps");
  assert.equal(requests[1].url, "http://127.0.0.1:19340/v1/apps/app%201/windows");
});

test("a native shortcut is created without a url", async () => {
  const { client, requests } = recordingClient({});
  await client.shortcuts.create({ name: "Editor", kind: "native", native: { exePath: "C:\\Tools\\editor.exe", windowTitle: "notes" } });
  assert.deepEqual(requests[0].body, { name: "Editor", kind: "native", native: { exePath: "C:\\Tools\\editor.exe", windowTitle: "notes" } });
});

/* ---------- DockPanda.connect ---------- */

const json = (body, status = 200) => new Response(JSON.stringify(body), { status });
const memoryStorage = (initial) => {
  const data = new Map(Object.entries(initial ?? {}));
  return { data, getItem: (k) => data.get(k) ?? null, setItem: (k, v) => data.set(k, v), removeItem: (k) => data.delete(k) };
};
/** A fake DockPanda: `routes` maps "METHOD /path" to a response or a function. */
function fakeFetch(routes) {
  const calls = [];
  const fetch = async (url, init = {}) => {
    const path = url.replace("http://127.0.0.1:19340/v1", "");
    const key = `${init.method ?? "GET"} ${path}`;
    calls.push({ key, init, body: init.body ? JSON.parse(init.body) : undefined });
    const route = routes[key];
    if (!route) throw new Error(`unexpected request ${key}`);
    return typeof route === "function" ? route(calls.filter((c) => c.key === key).length) : route.clone();
  };
  return { fetch, calls };
}
const browserScope = (extra = {}) => ({ location: { origin: "https://app.example.com" }, ...extra });
const fast = { pollDelayMs: 0, timeoutMs: 2000 };

test("connect uses the bridge DockPanda injected and makes no request", async () => {
  const { fetch, calls } = fakeFetch({});
  const scope = { __DOCKPANDA__: { endpoint: "http://127.0.0.1:19340/v1", token: "bridge-token" } };
  const client = await DockPanda.connect({ name: "Acme", fetch, scope });
  assert.equal(client.token, "bridge-token");
  assert.equal(calls.length, 0);
});

test("connect reuses a saved grant after verifying it with GET /capabilities", async () => {
  const { fetch, calls } = fakeFetch({ "GET /capabilities": json({ apiVersion: 1, features: {} }) });
  const storage = memoryStorage({ "dockpanda.grant": JSON.stringify({ token: "saved" }) });
  const client = await DockPanda.connect({ name: "Acme", fetch, scope: browserScope(), storage, ...fast });
  assert.equal(client.token, "saved");
  assert.deepEqual(calls.map((c) => c.key), ["GET /capabilities"]);
  assert.equal(calls[0].init.headers.Authorization, "Bearer saved");
});

test("connect asks, polls through pending, saves the token and returns a ready client", async () => {
  const { fetch, calls } = fakeFetch({
    "POST /connect": json({ requestId: "r1" }, 202),
    "GET /connect/r1": (n) => (n < 3 ? json({ status: "pending" }) : json({ status: "allowed", token: "fresh" })),
  });
  const storage = memoryStorage();
  const client = await DockPanda.connect({ name: "Acme", fetch, scope: browserScope(), storage, ...fast });
  assert.equal(client.token, "fresh");
  assert.equal(JSON.parse(storage.data.get("dockpanda.grant")).token, "fresh");
  assert.deepEqual(calls.map((c) => c.key), ["POST /connect", "GET /connect/r1", "GET /connect/r1", "GET /connect/r1"]);
  assert.deepEqual(calls[0].body, { name: "Acme" }, "a browser page is identified by its Origin, not by the body");
  assert.equal(calls[0].init.headers.Authorization, undefined, "asking needs no token");
});

test("connect from a script without an origin says it is local", async () => {
  const { fetch, calls } = fakeFetch({
    "POST /connect": json({ requestId: "r1" }, 202),
    "GET /connect/r1": json({ status: "allowed", token: "fresh" }),
  });
  await DockPanda.connect({ name: "Backup", fetch, scope: {}, ...fast });
  assert.deepEqual(calls[0].body, { name: "Backup", kind: "local" });
});

test("connect forgets a revoked grant and asks again", async () => {
  const { fetch, calls } = fakeFetch({
    "GET /capabilities": json({ error: { code: "unauthorized", message: "no" } }, 401),
    "POST /connect": json({ requestId: "r2" }, 202),
    "GET /connect/r2": json({ status: "allowed", token: "second" }),
  });
  const storage = memoryStorage({ "dockpanda.grant": JSON.stringify({ token: "revoked" }) });
  const client = await DockPanda.connect({ name: "Acme", fetch, scope: browserScope(), storage, ...fast });
  assert.equal(client.token, "second");
  assert.equal(JSON.parse(storage.data.get("dockpanda.grant")).token, "second");
  assert.deepEqual(calls.map((c) => c.key), ["GET /capabilities", "POST /connect", "GET /connect/r2"]);
});

test("connect rejects with denied when the user says no, and when asked again too soon", async () => {
  const storage = memoryStorage();
  const denied = fakeFetch({ "POST /connect": json({ requestId: "r1" }, 202), "GET /connect/r1": json({ status: "denied" }) });
  await assert.rejects(DockPanda.connect({ name: "Acme", fetch: denied.fetch, scope: browserScope(), storage, ...fast }), (e) => e.code === "denied");
  assert.equal(storage.data.size, 0);
  const cooldown = fakeFetch({ "POST /connect": json({ error: { code: "recently_denied", message: "wait" } }, 429) });
  await assert.rejects(DockPanda.connect({ name: "Acme", fetch: cooldown.fetch, scope: browserScope(), storage, ...fast }), (e) => e.code === "denied");
});

test("connect rejects with busy while another app waits for an answer", async () => {
  const { fetch } = fakeFetch({ "POST /connect": json({ error: { code: "request_pending", message: "busy" } }, 429) });
  await assert.rejects(DockPanda.connect({ name: "Acme", fetch, scope: browserScope(), ...fast }), (e) => e.code === "busy");
});

test("connect rejects with timeout when nobody answers, and when the request expired", async () => {
  const waiting = fakeFetch({ "POST /connect": json({ requestId: "r1" }, 202), "GET /connect/r1": json({ status: "pending" }) });
  await assert.rejects(DockPanda.connect({ name: "Acme", fetch: waiting.fetch, scope: browserScope(), pollDelayMs: 5, timeoutMs: 40 }), (e) => e.code === "timeout");
  const expired = fakeFetch({ "POST /connect": json({ requestId: "r1" }, 202), "GET /connect/r1": json({ error: { code: "request_not_found", message: "gone" } }, 404) });
  await assert.rejects(DockPanda.connect({ name: "Acme", fetch: expired.fetch, scope: browserScope(), ...fast }), (e) => e.code === "timeout");
});

test("connect rejects with unavailable when DockPanda is not running", async () => {
  const fetch = async () => { throw new TypeError("fetch failed"); };
  await assert.rejects(DockPanda.connect({ name: "Acme", fetch, scope: browserScope(), ...fast }), (e) => e.code === "unavailable");
  const saved = memoryStorage({ "dockpanda.grant": JSON.stringify({ token: "saved" }) });
  await assert.rejects(DockPanda.connect({ name: "Acme", fetch, scope: browserScope(), storage: saved, ...fast }), (e) => e.code === "unavailable");
  assert.equal(saved.data.size, 1, "a grant is kept when DockPanda is merely offline");
});

test("connect can be aborted and validates the app name", async () => {
  const controller = new AbortController();
  const fetch = async (url, init) => {
    controller.abort();
    if (init.signal.aborted) throw new DOMException("aborted", "AbortError");
    return json({}, 202);
  };
  await assert.rejects(DockPanda.connect({ name: "Acme", fetch, scope: browserScope(), signal: controller.signal, ...fast }), (e) => e.code === "aborted");
  await assert.rejects(DockPanda.connect({ name: " ", fetch, scope: browserScope() }), TypeError);
});

function windowRecorder(reply = { ok: true }, status = 200) {
  const requests = [];
  const client = new DockPandaClient({ token: "t", fetch: async (url, init = {}) => {
    requests.push({ url, method: init.method ?? "GET", body: init.body ? JSON.parse(init.body) : undefined });
    return status === 204 ? new Response(null, { status }) : new Response(JSON.stringify(reply), { status });
  }});
  return { client, requests };
}

test("window controls call the window endpoints with the right body", async () => {
  const { client, requests } = windowRecorder({ visible: true });
  await client.window.get();
  for (const action of ["minimize", "maximize", "unmaximize", "restore", "hide", "show", "focus", "close", "quit"]) {
    await client.window[action]();
  }
  await client.window.setAlwaysOnTop(true);
  await client.window.setSize(1024, 700);
  await client.window.setPosition(-20, 40);
  await client.window.setFullscreen(false);
  const base = "http://127.0.0.1:19340/v1";
  assert.deepEqual(requests[0], { url: `${base}/window`, method: "GET", body: undefined });
  const actions = requests.slice(1, 10);
  assert.ok(actions.every((r) => r.url === `${base}/window/actions` && r.method === "POST"));
  assert.deepEqual(actions.map((r) => r.body.action), ["minimize", "maximize", "unmaximize", "restore", "hide", "show", "focus", "close", "quit"]);
  assert.deepEqual(requests.slice(10), [
    { url: `${base}/window/always-on-top`, method: "PUT", body: { enabled: true } },
    { url: `${base}/window/size`, method: "PUT", body: { width: 1024, height: 700 } },
    { url: `${base}/window/position`, method: "PUT", body: { x: -20, y: 40 } },
    { url: `${base}/window/fullscreen`, method: "PUT", body: { enabled: false } },
  ]);
});

test("window control rejects with the stable unsupported code on mobile", async () => {
  const { client } = windowRecorder({ error: { code: "unsupported_capability", message: "no window" } }, 422);
  await assert.rejects(client.window.minimize(), (error) => error.code === "unsupported_capability" && error.status === 422);
});

test("settings, shortcut updates and desktop shortcuts use their endpoints", async () => {
  const { client, requests } = windowRecorder({ closeToTray: true, startMinimized: false, path: "/home/user/Desktop/Acme.desktop" });
  assert.equal((await client.settings.set({ closeToTray: true })).closeToTray, true);
  await client.settings.get();
  await client.shortcuts.update("abc/1", { name: "Acme", showAddressBar: true, standalone: true, fullscreen: false, profile: "work", icon: null });
  const created = await client.shortcuts.createDesktopShortcut("abc/1");
  assert.equal(created.path, "/home/user/Desktop/Acme.desktop");
  const base = "http://127.0.0.1:19340/v1";
  assert.deepEqual(requests, [
    { url: `${base}/settings`, method: "PUT", body: { closeToTray: true } },
    { url: `${base}/settings`, method: "GET", body: undefined },
    { url: `${base}/shortcuts/abc%2F1`, method: "PATCH", body: { name: "Acme", showAddressBar: true, standalone: true, fullscreen: false, profile: "work", icon: null } },
    { url: `${base}/shortcuts/abc%2F1/desktop-shortcut`, method: "POST", body: undefined },
  ]);
});

test("window.state events reach subscribers", async () => {
  const frame = { id: "e1", type: "window.state", panelId: "", payload: { minimized: true } };
  const client = new DockPandaClient({ token: "t", fetch: async () => new Response(`data: ${JSON.stringify(frame)}\n\n`) });
  const events = [];
  for await (const event of client.events.subscribe()) events.push(event);
  assert.equal(events[0].type, "window.state");
  assert.equal(events[0].payload.minimized, true);
});

test("theme.get, set and reset use /theme and pass the theme through", async () => {
  const requests = [];
  const client = new DockPandaClient({ token: "t", fetch: async (url, init) => {
    requests.push({ url, method: init.method ?? "GET", body: init.body === undefined ? undefined : JSON.parse(init.body) });
    return new Response(JSON.stringify({ mode: "dark", tokens: { "--accent": "#ff6600" } }), { status: 200 });
  } });
  const theme = { mode: "dark", tokens: { "--accent": "#ff6600" } };
  assert.deepEqual(await client.theme.set(theme), theme);
  await client.theme.get();
  await client.theme.reset();
  await client.theme.set();
  const base = "http://127.0.0.1:19340/v1";
  assert.deepEqual(requests, [
    { url: `${base}/theme`, method: "PUT", body: theme },
    { url: `${base}/theme`, method: "GET", body: undefined },
    { url: `${base}/theme`, method: "DELETE", body: undefined },
    { url: `${base}/theme`, method: "PUT", body: {} },
  ]);
});

test("theme.changed events carry the stored theme", async () => {
  const frame = { id: "e1", type: "theme.changed", timestamp: 1, payload: { mode: "light", tokens: {}, css: "a{}" } };
  const client = new DockPandaClient({ token: "t", fetch: async () => new Response(`data: ${JSON.stringify(frame)}\n\n`) });
  const events = [];
  for await (const event of client.events.subscribe()) events.push(event);
  assert.deepEqual(events, [frame]);
});

test("manifest calls hit the manifest endpoints and invalid_manifest keeps its pointers", async () => {
  const seen = [];
  const reply = (status, body) => new Response(JSON.stringify(body), { status, headers: { "Content-Type": "application/json" } });
  const client = new DockPandaClient({
    token: "secret",
    baseUrl: "http://127.0.0.1:19340/v1",
    fetch: async (url, init) => {
      seen.push([init.method ?? "GET", url.replace("http://127.0.0.1:19340", ""), init.body && JSON.parse(init.body)]);
      return url.endsWith("/validate") ? reply(200, { valid: true, errors: [], warnings: [] })
        : init.method === "PUT" ? reply(400, { error: { code: "invalid_manifest", message: "/url: bad", details: [{ pointer: "/url", message: "bad" }] } })
        : reply(200, {});
    },
  });
  await client.manifest.get("a b");
  await client.manifest.patch("id1", { display: { autoHideSidebar: true } });
  await client.manifest.validate({ name: "x" });
  await client.templates.list();
  await client.manifest.schema();
  await client.shortcuts.createFromTemplate("kiosk");
  await client.shortcuts.createFromTemplate("kiosk", { url: "https://x.example.com" });
  assert.deepEqual(seen, [
    ["GET", "/v1/shortcuts/a%20b/manifest", undefined],
    ["PATCH", "/v1/shortcuts/id1/manifest", { display: { autoHideSidebar: true } }],
    ["POST", "/v1/manifests/validate", { name: "x" }],
    ["GET", "/v1/templates", undefined],
    ["GET", "/v1/manifest/schema", undefined],
    ["POST", "/v1/shortcuts/from-template", { templateId: "kiosk" }],
    ["POST", "/v1/shortcuts/from-template", { templateId: "kiosk", overrides: { url: "https://x.example.com" } }],
  ]);
  const failure = await client.manifest.set("id1", { name: "x" }).catch((error) => error);
  assert.equal(failure.code, "invalid_manifest");
  assert.deepEqual(failure.details, [{ pointer: "/url", message: "bad" }]);
});

test("installedApps lists and launches by id, encoding the id into the path", async () => {
  const requests = [];
  const client = new DockPandaClient({ token: "t", fetch: async (url, init) => {
    requests.push({ url, method: init.method ?? "GET", body: init.body });
    return url.endsWith("/launch")
      ? new Response(JSON.stringify({ launched: true, app: { id: "app_0123456789abcdef", name: "Notes", kind: "bundle" } }), { status: 202 })
      : new Response(JSON.stringify({ apps: [{ id: "app_0123456789abcdef", name: "Notes", kind: "bundle" }] }), { status: 200 });
  }});
  assert.equal((await client.installedApps.list()).apps[0].name, "Notes");
  assert.equal((await client.installedApps.launch("app_0123456789abcdef")).launched, true);
  await client.installedApps.launch("../x y");
  assert.deepEqual(requests.map((r) => [r.method, r.url]), [
    ["GET", "http://127.0.0.1:19340/v1/installed-apps"],
    ["POST", "http://127.0.0.1:19340/v1/installed-apps/app_0123456789abcdef/launch"],
    ["POST", "http://127.0.0.1:19340/v1/installed-apps/..%2Fx%20y/launch"],
  ]);
  assert.ok(requests.every((r) => r.body === undefined), "a launch sends no body");
});

test("installedApps surfaces scope_required", async () => {
  const client = new DockPandaClient({ token: "t", fetch: async () => new Response(JSON.stringify({ error: { code: "scope_required", message: "ask for apps.launch" } }), { status: 403 }) });
  await assert.rejects(client.installedApps.list(), (e) => e.code === "scope_required" && e.status === 403);
});

test("connect sends the scopes it asks for and saves them with the token", async () => {
  const { fetch, calls } = fakeFetch({
    "POST /connect": json({ requestId: "r1" }, 202),
    "GET /connect/r1": json({ status: "allowed", token: "scoped" }),
  });
  const storage = memoryStorage();
  const client = await DockPanda.connect({ name: "Acme", scopes: ["apps.launch", "apps.launch"], fetch, scope: browserScope(), storage, ...fast });
  assert.equal(client.token, "scoped");
  assert.deepEqual(calls[0].body, { name: "Acme", scopes: ["apps.launch"] });
  assert.deepEqual(JSON.parse(storage.data.get("dockpanda.grant")), { token: "scoped", scopes: ["apps.launch"] });
  await assert.rejects(DockPanda.connect({ name: "Acme", scopes: "apps.launch", fetch, scope: browserScope(), storage }), TypeError);
});

test("connect asks again when the saved grant lacks a requested scope", async () => {
  const { fetch, calls } = fakeFetch({
    "POST /connect": json({ requestId: "r1" }, 202),
    "GET /connect/r1": json({ status: "allowed", token: "upgraded" }),
  });
  const storage = memoryStorage({ "dockpanda.grant": JSON.stringify({ token: "old" }) });
  const client = await DockPanda.connect({ name: "Acme", scopes: ["apps.launch"], fetch, scope: browserScope(), storage, ...fast });
  assert.equal(client.token, "upgraded");
  assert.equal(calls[0].key, "POST /connect", "the old token is not even tried");

  const again = fakeFetch({ "GET /capabilities": json({ apiVersion: 1, features: {} }) });
  const reused = await DockPanda.connect({ name: "Acme", scopes: ["apps.launch"], fetch: again.fetch, scope: browserScope(), storage, ...fast });
  assert.equal(reused.token, "upgraded", "a grant that has the scope is reused");
});

test("shortcut profiles: add, remove and open with a chosen profile", async () => {
  const requests = [];
  const client = new DockPandaClient({ token: "t", fetch: async (url, init) => {
    requests.push({ url, method: init.method ?? "GET", body: init.body ? JSON.parse(init.body) : undefined });
    return new Response(JSON.stringify({ id: "s1" }), { status: 200 });
  }});
  await client.shortcuts.addProfile("s1", { name: "work" });
  await client.shortcuts.addProfile("s1", { profile: "personal" });
  await client.shortcuts.removeProfile("s1", "p 1");
  await client.shortcuts.open("s1", { profile: "work" });
  assert.deepEqual(requests, [
    { url: "http://127.0.0.1:19340/v1/shortcuts/s1/profiles", method: "POST", body: { name: "work" } },
    { url: "http://127.0.0.1:19340/v1/shortcuts/s1/profiles", method: "POST", body: { profile: "personal" } },
    { url: "http://127.0.0.1:19340/v1/shortcuts/s1/profiles/p%201", method: "DELETE", body: undefined },
    { url: "http://127.0.0.1:19340/v1/shortcuts/s1/open", method: "POST", body: { profile: "work" } },
  ]);
});
