import test from "node:test";
import assert from "node:assert/strict";
import { createDashboardServer } from "./server.mjs";
import { start } from "./app.js";

/** A just-enough DOM: elements remember their text, children and handlers. */
function fakeDocument() {
  const make = (tag = "div") => {
    const node = {
      tag, children: [], handlers: {}, dataset: {}, textContent: "", className: "", disabled: false, value: "",
      append(...items) { node.children.push(...items); },
      replaceChildren(...items) { node.children = items; },
      addEventListener(name, fn) { node.handlers[name] = fn; },
      reset() { for (const field of Object.values(node.fields ?? {})) field.value = ""; },
    };
    return node;
  };
  const nodes = new Map();
  const get = (selector) => { if (!nodes.has(selector)) nodes.set(selector, make()); return nodes.get(selector); };
  const form = get("#server-form");
  form.fields = { name: { value: "" }, url: { value: "" } };
  form.elements = { namedItem: (name) => form.fields[name] };
  return { querySelector: get, createElement: make, get };
}

function fakeClient(overrides = {}) {
  const calls = [];
  const saved = [];
  const client = {
    calls,
    capabilities: { get: async () => ({ features: { shortcuts: { available: true }, fullscreen: { available: true } } }) },
    shortcuts: {
      list: async () => saved.slice(),
      create: async (body) => { calls.push(["create", body]); const item = { id: "s1", ...body }; saved.push(item); return item; },
      open: async (id) => { calls.push(["open", id]); return { windowId: "panel-1" }; },
    },
    window: { setFullscreen: async (enabled) => { calls.push(["fullscreen", enabled]); return { enabled }; } },
    ...overrides,
  };
  return client;
}

test("the dashboard saves a server, opens it and toggles fullscreen through the SDK client", async () => {
  const document = fakeDocument();
  const client = fakeClient();
  await start(client, document);
  assert.equal(document.get("#connection").textContent, "Connected to DockPanda.");
  assert.match(document.get("#shortcuts").children[0].textContent, /No saved servers/);

  const form = document.get("#server-form");
  form.fields.name.value = "  Team  ";
  form.fields.url.value = "https://example.com";
  await form.handlers.submit({ preventDefault() {} });
  assert.deepEqual(client.calls.slice(0, 2), [["create", { name: "Team", url: "https://example.com" }], ["open", "s1"]]);
  assert.match(document.get("#message").textContent, /Saved Team and opened panel-1/);
  assert.equal(document.get("#shortcuts").children.length, 1, "the list shows the saved server");

  await document.get("#fullscreen-on").handlers.click();
  assert.deepEqual(client.calls.at(-1), ["fullscreen", true]);
  await document.get("#fullscreen-off").handlers.click();
  assert.deepEqual(client.calls.at(-1), ["fullscreen", false]);
});

test("a refused or failing call is shown, not thrown", async () => {
  const document = fakeDocument();
  const client = fakeClient({
    shortcuts: {
      list: async () => [],
      create: async () => { throw Object.assign(new Error("Not allowed"), { code: "permission_denied" }); },
      open: async () => ({}),
    },
  });
  await start(client, document);
  const form = document.get("#server-form");
  form.fields.name.value = "Team";
  form.fields.url.value = "https://example.com";
  await form.handlers.submit({ preventDefault() {} });
  assert.equal(document.get("#message").dataset.state, "error");
  assert.match(document.get("#message").textContent, /permission_denied: Not allowed/);
});

test("a backend without shortcuts says so", async () => {
  const document = fakeDocument();
  await start(fakeClient({ capabilities: { get: async () => ({ features: {} }) } }), document);
  assert.equal(document.get("#connection").dataset.state, "error");
  assert.match(document.get("#connection").textContent, /does not support shortcuts and fullscreen/);
});

test("the static server serves the page and the SDK only, read-only, and nothing else", async (t) => {
  const server = createDashboardServer({ port: 0 });
  const { port } = await server.start();
  t.after(() => new Promise((resolve) => server.close(resolve)));
  const base = `http://127.0.0.1:${port}`;
  const page = await fetch(base + "/");
  assert.equal(page.status, 200);
  const html = await page.text();
  assert.match(html, /\/main\.js/);
  assert.doesNotMatch(html, /csrf|secret|proxy/i, "no secret or proxy plumbing in the page");
  assert.equal((await fetch(base + "/sdk/index.js")).status, 200);
  assert.equal((await fetch(base + "/app.js")).status, 200);
  assert.equal((await fetch(base + "/../package.json")).status, 404);
  assert.equal((await fetch(base + "/server.mjs")).status, 404);
  assert.equal((await fetch(base + "/api/v1/shortcuts")).status, 404, "there is no API proxy");
  assert.equal((await fetch(base + "/", { method: "POST", body: "x" })).status, 405);
});
