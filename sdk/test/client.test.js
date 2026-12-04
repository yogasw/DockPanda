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
