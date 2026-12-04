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
