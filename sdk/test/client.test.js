import test from "node:test";
import assert from "node:assert/strict";
import { DockPandaClient } from "../src/index.js";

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

test("replaces paired origins with PUT /origins", async () => {
  let request;
  const client = new DockPandaClient({ token: "t", fetch: async (url, init) => {
    request = { url, init };
    return new Response(JSON.stringify({ origins: ["https://wick.example.com"] }), { status: 200 });
  }});
  assert.deepEqual(await client.origins.set(["https://wick.example.com/"]), { origins: ["https://wick.example.com"] });
  assert.equal(request.url, "http://127.0.0.1:19340/v1/origins");
  assert.equal(request.init.method, "PUT");
  assert.deepEqual(JSON.parse(request.init.body), { origins: ["https://wick.example.com/"] });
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
