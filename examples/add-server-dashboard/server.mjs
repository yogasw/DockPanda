// A tiny static server for the example. It serves the page and the SDK; it never talks to DockPanda,
// because the page reaches DockPanda through `window.dockpanda` once it is open inside DockPanda.
import { createServer } from "node:http";
import { readFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import path from "node:path";

const ROOT = path.dirname(fileURLToPath(import.meta.url));
const REPO_ROOT = path.resolve(ROOT, "../..");
const TEXT = "text/html; charset=utf-8";
const JS = "text/javascript; charset=utf-8";
const STATIC_FILES = new Map([
  ["/", [path.join(ROOT, "index.html"), TEXT]],
  ["/index.html", [path.join(ROOT, "index.html"), TEXT]],
  ["/style.css", [path.join(ROOT, "style.css"), "text/css; charset=utf-8"]],
  ["/main.js", [path.join(ROOT, "main.js"), JS]],
  ["/app.js", [path.join(ROOT, "app.js"), JS]],
  ["/sdk/index.js", [path.join(REPO_ROOT, "sdk/src/index.js"), JS]],
]);

export function createDashboardServer({ host = "127.0.0.1", port = 4173 } = {}) {
  const server = createServer(async (request, response) => {
    const headers = { "X-Content-Type-Options": "nosniff", "Cache-Control": "no-store" };
    if (request.method !== "GET" && request.method !== "HEAD") {
      response.writeHead(405, { ...headers, Allow: "GET, HEAD" }).end();
      return;
    }
    const entry = STATIC_FILES.get(new URL(request.url, "http://localhost").pathname);
    if (!entry) {
      response.writeHead(404, headers).end("Not found");
      return;
    }
    try {
      const body = await readFile(entry[0]);
      response.writeHead(200, { ...headers, "Content-Type": entry[1] });
      response.end(request.method === "HEAD" ? undefined : body);
    } catch {
      response.writeHead(500, headers).end("Could not read the file");
    }
  });
  server.start = () => new Promise((resolve, reject) => {
    server.once("error", reject);
    server.listen(port, host, () => resolve(server.address()));
  });
  return server;
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const address = await createDashboardServer({ port: Number(process.env.PORT) || 4173 }).start();
  console.log(`Add Server dashboard on http://127.0.0.1:${address.port}. Open it inside DockPanda (Add server).`);
}
