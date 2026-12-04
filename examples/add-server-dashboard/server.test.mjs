import test from "node:test";
import assert from "node:assert/strict";
import { createServer } from "node:http";
import { DockPandaClient } from "../../sdk/src/index.js";
import { createDashboardServer } from "./server.mjs";

function listen(server) {
  return new Promise((resolve, reject) => {
    server.once("error", reject);
    server.listen(0, "127.0.0.1", () => resolve(server.address().port));
  });
}

function close(server) {
  return new Promise((resolve, reject) => server.close((error) => error ? reject(error) : resolve()));
}

test("proxy keeps the API token server-side and runs SDK create/open/fullscreen requests", async (t) => {
  const received = [];
  const upstream = createServer(async (request, response) => {
    let body = "";
    for await (const chunk of request) body += chunk;
    received.push({ method: request.method, url: request.url, authorization: request.headers.authorization, body });
    response.setHeader("Content-Type", "application/json");
    if (request.method === "POST" && request.url === "/v1/shortcuts") {
      response.writeHead(201).end(JSON.stringify({ id: "shortcut-1", name: "Team", url: "https://example.com" }));
    } else if (request.method === "POST" && request.url === "/v1/shortcuts/shortcut-1/open") {
      response.writeHead(200).end(JSON.stringify({ windowId: "panel-1", profile: "default" }));
    } else if (request.method === "PUT" && request.url === "/v1/window/fullscreen") {
      response.writeHead(200).end(JSON.stringify({ enabled: JSON.parse(body).enabled }));
    } else {
      response.writeHead(404).end(JSON.stringify({ error: { code: "not_found", message: "missing" } }));
    }
  });
  const upstreamPort = await listen(upstream);
  const token = "test-secret-that-must-not-reach-the-page";
  const dashboard = createDashboardServer({ token, apiBaseUrl: `http://127.0.0.1:${upstreamPort}/v1`, port: 0 });
  const dashboardPort = await listen(dashboard);
  t.after(async () => {
    await close(dashboard);
    await close(upstream);
  });
  const origin = `http://127.0.0.1:${dashboardPort}`;
  const browserFetch = (input, init = {}) => {
    const headers = new Headers(init.headers ?? {});
    headers.delete("Authorization");
    headers.set("X-DockPanda-CSRF", dashboard.csrfToken);
    headers.set("Origin", origin);
    return fetch(new URL(input, origin), { ...init, headers, mode: "same-origin", credentials: "omit" });
  };
  const client = new DockPandaClient({ baseUrl: `${origin}/api/v1`, token: "browser-placeholder", fetch: browserFetch });

  const page = await fetch(origin);
  const html = await page.text();
  assert.equal(page.status, 200);
  assert.ok(html.includes(dashboard.csrfToken));
  assert.ok(!html.includes(token));
  assert.equal(page.headers.get("content-security-policy").includes("connect-src 'self'"), true);

  const shortcut = await client.shortcuts.create({ name: "Team", url: "https://example.com" });
  const opened = await client.shortcuts.open(shortcut.id);
  const fullscreen = await client.window.setFullscreen(true);
  assert.equal(opened.windowId, "panel-1");
  assert.deepEqual(fullscreen, { enabled: true });
  assert.deepEqual(received.map(({ method, url }) => [method, url]), [
    ["POST", "/v1/shortcuts"],
    ["POST", "/v1/shortcuts/shortcut-1/open"],
    ["PUT", "/v1/window/fullscreen"],
  ]);
  assert.ok(received.every((request) => request.authorization === `Bearer ${token}`));
  assert.ok(received.every((request) => !request.body.includes(token)));
});

test("proxy rejects requests with a foreign origin, missing CSRF key, or alternate host", async (t) => {
  const dashboard = createDashboardServer({ token: "secret", port: 0 });
  const port = await listen(dashboard);
  t.after(() => close(dashboard));
  const origin = `http://127.0.0.1:${port}`;
  const url = `${origin}/api/v1/capabilities`;
  const foreignOrigin = await fetch(url, {
    headers: { Origin: "https://attacker.invalid", "X-DockPanda-CSRF": dashboard.csrfToken },
  });
  assert.equal(foreignOrigin.status, 403);
  const noCsrf = await fetch(url, { headers: { Origin: origin } });
  assert.equal(noCsrf.status, 403);
  const alternateHost = await fetch(url, { headers: { Host: `localhost:${port}` } });
  assert.equal(alternateHost.status, 403);
});
