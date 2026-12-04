import { createServer } from "node:http";
import { randomBytes, timingSafeEqual } from "node:crypto";
import { readFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import path from "node:path";
import { Readable } from "node:stream";
import { pipeline } from "node:stream/promises";

const ROOT = path.dirname(fileURLToPath(import.meta.url));
const REPO_ROOT = path.resolve(ROOT, "../..");
const STATIC_FILES = new Map([
  ["/", [path.join(ROOT, "index.html"), "text/html; charset=utf-8"]],
  ["/index.html", [path.join(ROOT, "index.html"), "text/html; charset=utf-8"]],
  ["/style.css", [path.join(ROOT, "style.css"), "text/css; charset=utf-8"]],
  ["/app.js", [path.join(ROOT, "app.js"), "text/javascript; charset=utf-8"]],
  ["/sdk/index.js", [path.join(REPO_ROOT, "sdk/src/index.js"), "text/javascript; charset=utf-8"]],
]);
const MAX_REQUEST_BYTES = 1024 * 1024;

function isLoopback(address) {
  return address === "127.0.0.1" || address === "::1" || address === "::ffff:127.0.0.1";
}

function json(response, status, body) {
  response.writeHead(status, {
    "Content-Type": "application/json; charset=utf-8",
    "Cache-Control": "no-store",
    "X-Content-Type-Options": "nosniff",
  });
  response.end(JSON.stringify(body));
}

async function readBody(request) {
  const chunks = [];
  let size = 0;
  for await (const chunk of request) {
    size += chunk.length;
    if (size > MAX_REQUEST_BYTES) throw new Error("request_too_large");
    chunks.push(chunk);
  }
  return Buffer.concat(chunks);
}

function validCsrf(request, expected) {
  const supplied = request.headers["x-dockpanda-csrf"];
  if (typeof supplied !== "string") return false;
  const actual = Buffer.from(supplied);
  const required = Buffer.from(expected);
  return actual.length === required.length && timingSafeEqual(actual, required);
}

export function createDashboardServer({
  token,
  apiBaseUrl = "http://127.0.0.1:19340/v1",
  host = "127.0.0.1",
  port = 4173,
} = {}) {
  if (!token || typeof token !== "string") throw new TypeError("A DockPanda API token is required");
  const apiBase = new URL(apiBaseUrl);
  if (apiBase.protocol !== "http:" || apiBase.hostname !== "127.0.0.1" || apiBase.pathname !== "/v1") {
    throw new TypeError("The DockPanda API must use its loopback HTTP /v1 endpoint");
  }
  if (host !== "127.0.0.1") throw new TypeError("The dashboard must bind to 127.0.0.1");
  const csrfToken = randomBytes(32).toString("hex");
  const server = createServer(async (request, response) => {
    if (!isLoopback(request.socket.remoteAddress)) {
      return json(response, 403, { error: { code: "loopback_only", message: "Loopback clients only" } });
    }
    const serverAddress = server.address();
    const expectedHost = `${host}:${serverAddress.port}`;
    if (request.headers.host !== expectedHost) {
      return json(response, 403, { error: { code: "invalid_host", message: "Use the dashboard loopback address" } });
    }
    const origin = `http://${expectedHost}`;
    let url;
    try {
      url = new URL(request.url, origin);
    } catch {
      return json(response, 400, { error: { code: "invalid_url", message: "Invalid request path" } });
    }

    if (url.pathname.startsWith("/api/")) {
      if (request.method === "OPTIONS") return json(response, 405, { error: { code: "method_not_allowed", message: "Preflight requests are not supported" } });
      if (request.headers.origin && request.headers.origin !== origin) {
        return json(response, 403, { error: { code: "invalid_origin", message: "Cross-origin requests are not allowed" } });
      }
      if (!validCsrf(request, csrfToken)) {
        return json(response, 403, { error: { code: "csrf_rejected", message: "A valid same-origin request token is required" } });
      }
      if (!["GET", "HEAD", "POST", "PUT", "PATCH", "DELETE"].includes(request.method)) {
        return json(response, 405, { error: { code: "method_not_allowed", message: "Unsupported API proxy method" } });
      }
      if (!url.pathname.startsWith("/api/v1/")) {
        return json(response, 404, { error: { code: "not_found", message: "Unknown proxy path" } });
      }
      const suffix = url.pathname.slice("/api/v1".length);
      const upstream = `${apiBase.origin}${apiBase.pathname}${suffix}${url.search}`;
      let body;
      try {
        body = ["GET", "HEAD"].includes(request.method) ? undefined : await readBody(request);
      } catch {
        return json(response, 413, { error: { code: "request_too_large", message: "Request body exceeds 1 MiB" } });
      }
      const controller = new AbortController();
      const abortUpstreamOnDisconnect = () => {
        if (!response.writableEnded) controller.abort();
      };
      response.once("close", abortUpstreamOnDisconnect);
      let upstreamResponse;
      try {
        upstreamResponse = await fetch(upstream, {
          method: request.method,
          headers: {
            Authorization: `Bearer ${token}`,
            ...(request.headers["content-type"] ? { "Content-Type": request.headers["content-type"] } : {}),
            ...(request.headers.accept ? { Accept: request.headers.accept } : {}),
            ...(request.headers["last-event-id"] ? { "Last-Event-ID": request.headers["last-event-id"] } : {}),
          },
          body,
          redirect: "manual",
          signal: controller.signal,
        });
      } catch {
        response.off("close", abortUpstreamOnDisconnect);
        if (!response.headersSent && !response.destroyed) {
          json(response, 502, { error: { code: "dockpanda_unavailable", message: "Could not reach DockPanda on loopback" } });
        }
        return;
      }
      response.writeHead(upstreamResponse.status, {
        "Content-Type": upstreamResponse.headers.get("content-type") ?? "application/json",
        "Cache-Control": "no-store",
        "X-Content-Type-Options": "nosniff",
      });
      try {
        if (upstreamResponse.body) {
          await pipeline(Readable.fromWeb(upstreamResponse.body), response);
        } else {
          response.end();
        }
      } catch {
        if (!controller.signal.aborted && !response.destroyed) response.destroy();
      } finally {
        response.off("close", abortUpstreamOnDisconnect);
        if (!controller.signal.aborted) controller.abort();
      }
      return;
    }

    if (request.method !== "GET" && request.method !== "HEAD") {
      return json(response, 405, { error: { code: "method_not_allowed", message: "Static files are read-only" } });
    }
    const file = STATIC_FILES.get(url.pathname);
    if (!file) return json(response, 404, { error: { code: "not_found", message: "Dashboard asset not found" } });
    try {
      let contents = await readFile(file[0]);
      if (url.pathname === "/" || url.pathname === "/index.html") {
        contents = Buffer.from(contents.toString("utf8").replaceAll("__DOCKPANDA_CSRF__", csrfToken));
      }
      response.writeHead(200, {
        "Content-Type": file[1],
        "Cache-Control": "no-store",
        "Content-Security-Policy": "default-src 'self'; script-src 'self'; style-src 'self'; connect-src 'self'; img-src 'self' data:; object-src 'none'; base-uri 'none'; form-action 'self'; frame-ancestors 'none'",
        "X-Content-Type-Options": "nosniff",
        "X-Frame-Options": "DENY",
        "Referrer-Policy": "no-referrer",
      });
      response.end(request.method === "HEAD" ? undefined : contents);
    } catch {
      json(response, 500, { error: { code: "asset_unavailable", message: "Dashboard asset could not be read" } });
    }
  });
  server.csrfToken = csrfToken;
  return server;
}

async function promptForToken() {
  if (!process.stdin.isTTY || typeof process.stdin.setRawMode !== "function") {
    throw new Error("Run from a terminal to enter the API token, or set DOCKPANDA_API_TOKEN in the environment.");
  }
  process.stdout.write("DockPanda API token (input hidden): ");
  process.stdin.setRawMode(true);
  process.stdin.resume();
  return new Promise((resolve, reject) => {
    let value = "";
    const finish = (error) => {
      process.stdin.setRawMode(false);
      process.stdin.pause();
      process.stdin.off("data", onData);
      process.stdout.write("\n");
      if (error) reject(error);
      else resolve(value.trim());
    };
    const onData = (chunk) => {
      for (const char of chunk.toString("utf8")) {
        if (char === "\u0003") return finish(new Error("Cancelled"));
        if (char === "\r" || char === "\n") return finish();
        if (char === "\u007f" || char === "\b") value = value.slice(0, -1);
        else if (char >= " ") value += char;
      }
    };
    process.stdin.on("data", onData);
  });
}

async function main() {
  const token = process.env.DOCKPANDA_API_TOKEN || await promptForToken();
  if (!token) throw new Error("The API token cannot be empty.");
  const port = Number(process.env.PORT || 4173);
  const server = createDashboardServer({ token, port });
  await new Promise((resolve, reject) => {
    server.once("error", reject);
    server.listen(port, "127.0.0.1", resolve);
  });
  process.stdout.write(`Dashboard ready at http://127.0.0.1:${server.address().port}\n`);
  process.stdout.write("The API token remains in this process and is not sent to the browser. Press Ctrl+C to stop.\n");
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main().catch((error) => {
    process.stderr.write(`${error.message}\n`);
    process.exitCode = 1;
  });
}
