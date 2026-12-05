const DEFAULT_BASE_URL = "http://127.0.0.1:19340/v1";
const GRANT_KEY = "dockpanda.grant";

/** Authenticated client for DockPanda's local loopback API. Keep the token in trusted local code. */
export class DockPandaClient {
  /**
   * Builds a client from the bridge DockPanda injects into a dashboard page
   * (`window.__DOCKPANDA__`). It exists only in a page opened by a shortcut
   * marked `dashboard: true` whose origin is connected, so nothing is copy-pasted.
   */
  static fromWindow(scope = globalThis, options = {}) {
    const bridge = scope?.__DOCKPANDA__;
    if (!bridge || typeof bridge.token !== "string") {
      throw new Error("The DockPanda bridge is not available: open this page from a dashboard shortcut on a connected website");
    }
    return new DockPandaClient({ baseUrl: bridge.endpoint, token: bridge.token, ...options });
  }

  constructor({ baseUrl = DEFAULT_BASE_URL, token, fetch: fetchImpl = (...args) => globalThis.fetch(...args) }) {
    if (!token || typeof token !== "string") throw new TypeError("A local API token is required");
    this.baseUrl = baseUrl.replace(/\/$/, "");
    this.token = token;
    this.fetch = fetchImpl;
    this.capabilities = { get: () => this.#request("/capabilities") };
    this.profiles = { list: () => this.listProfiles(), create: (name) => this.createProfile(name) };
    this.shortcuts = {
      list: () => this.#request("/shortcuts"),
      create: (shortcut) => this.#request("/shortcuts", { method: "POST", body: shortcut }),
      update: (id, shortcut) => this.#request(`/shortcuts/${encodeURIComponent(id)}`, { method: "PATCH", body: shortcut }),
      remove: (id) => this.#request(`/shortcuts/${encodeURIComponent(id)}`, { method: "DELETE" }),
      open: (id, options) => this.#request(`/shortcuts/${encodeURIComponent(id)}/open`, { method: "POST", body: options }),
      // Profiles of one app, like a browser's: `addProfile(id, { name })` makes a new one, `{ profile }` attaches an existing one.
      // `open(id, { profile })` opens with one of them (the default when left out) and never changes the default.
      addProfile: (id, profile) => this.#request(`/shortcuts/${encodeURIComponent(id)}/profiles`, { method: "POST", body: profile }),
      removeProfile: (id, profileId) => this.#request(`/shortcuts/${encodeURIComponent(id)}/profiles/${encodeURIComponent(profileId)}`, { method: "DELETE" }),
      createFromTemplate: (templateId, overrides) => this.#request("/shortcuts/from-template", { method: "POST", body: overrides === undefined ? { templateId } : { templateId, overrides } }),
      createDesktopShortcut: (id) => this.#request(`/shortcuts/${encodeURIComponent(id)}/desktop-shortcut`, { method: "POST" }),
    };
    this.settings = {
      get: () => this.#request("/settings"),
      set: (settings) => this.#request("/settings", { method: "PUT", body: settings }),
    };
    // One declarative manifest per shortcut (`dockpanda.manifest/v1`). `set` replaces it, `patch` is a JSON merge patch.
    this.manifest = {
      get: (id) => this.#request(`/shortcuts/${encodeURIComponent(id)}/manifest`),
      set: (id, manifest) => this.#request(`/shortcuts/${encodeURIComponent(id)}/manifest`, { method: "PUT", body: manifest }),
      patch: (id, partial) => this.#request(`/shortcuts/${encodeURIComponent(id)}/manifest`, { method: "PATCH", body: partial }),
      validate: (manifest) => this.#request("/manifests/validate", { method: "POST", body: manifest }),
      // The JSON Schema of a manifest: titles, descriptions, defaults, enums and x-widget hints for every field.
      schema: () => this.#request("/manifest/schema"),
    };
    this.templates = { list: () => this.#request("/templates") };
    // The look of the DockPanda shell. `set` replaces the whole theme; `reset` restores the built-in look.
    this.theme = {
      get: () => this.#request("/theme"),
      set: (theme = {}) => this.#request("/theme", { method: "PUT", body: theme }),
      reset: () => this.#request("/theme", { method: "DELETE" }),
    };
    // Managing grants needs the master token; a connected app cannot list or revoke others.
    this.grants = {
      list: () => this.#request("/grants"),
      revoke: (origin) => this.#request(`/grants?origin=${encodeURIComponent(origin)}`, { method: "DELETE" }),
    };
    this.apps = {
      list: () => this.#request("/apps"),
      inspect: (url) => this.#request("/apps/inspect", { method: "POST", body: { url } }),
    };
    // The OS apps installed on this computer. Both calls need the `apps.launch` scope: ask for it with
    // `DockPanda.connect({ scopes: ["apps.launch"] })`. A launch names a catalog id from `list`, never a path.
    this.installedApps = {
      list: () => this.#request("/installed-apps"),
      launch: (id) => this.#request(`/installed-apps/${encodeURIComponent(id)}/launch`, { method: "POST" }),
    };
    this.windows = {
      listNative: (appId) => this.#request(`/apps/${encodeURIComponent(appId)}/windows`),
    };
    this.panels = {
      list: () => this.#request("/panels"),
      // `{ nativeWindow }` embeds a desktop app window from `windows.listNative`
      // (Windows); otherwise `{ url }` opens a page.
      open: ({ url, nativeWindow, profile, x, y, width, height, visible } = {}) => nativeWindow !== undefined
        ? this.openPanel({ nativeWindow, ...definedOnly({ x, y, width, height, visible }) })
        : this.openPanel({
          target: { type: "web", url },
          ...definedOnly({ profile, x, y, width, height, visible }),
        }),
      navigate: (id, url) => this.#panelAction(id, "navigate", { url }),
      back: (id) => this.#panelAction(id, "back"),
      forward: (id) => this.#panelAction(id, "forward"),
      reload: (id) => this.#panelAction(id, "reload"),
      stop: (id) => this.#panelAction(id, "stop"),
      getLayout: () => this.#request("/panels/layout"),
      setLayout: (layout) => this.#request("/panels/layout", { method: "PATCH", body: layout }),
      focus: (id) => this.#panelAction(id, "focus"),
      hide: (id) => this.#panelAction(id, "hide"),
      show: (id) => this.#panelAction(id, "show"),
      maximize: (id) => this.#panelAction(id, "maximize"),
      close: (id) => this.#panelAction(id, "close"),
    };
    this.window = {
      get: () => this.#request("/window"),
      minimize: () => this.#windowAction("minimize"),
      maximize: () => this.#windowAction("maximize"),
      unmaximize: () => this.#windowAction("unmaximize"),
      restore: () => this.#windowAction("restore"),
      hide: () => this.#windowAction("hide"),
      show: () => this.#windowAction("show"),
      focus: () => this.#windowAction("focus"),
      close: () => this.#windowAction("close"),
      quit: () => this.#windowAction("quit"),
      setAlwaysOnTop: (enabled) => this.#request("/window/always-on-top", { method: "PUT", body: { enabled } }),
      setSize: (width, height) => this.#request("/window/size", { method: "PUT", body: { width, height } }),
      setPosition: (x, y) => this.#request("/window/position", { method: "PUT", body: { x, y } }),
      setFullscreen: (enabled) => this.#request("/window/fullscreen", { method: "PUT", body: { enabled } }),
    };
    this.notifications = {
      getPermission: (id) => this.#request(`/panels/${encodeURIComponent(id)}/notification-permission`),
      requestPermission: (id) => this.#request(`/panels/${encodeURIComponent(id)}/notification-permission`, { method: "POST" }),
      setPolicy: (id, delivery) => this.#request(`/panels/${encodeURIComponent(id)}/notification-policy`, { method: "PUT", body: { delivery } }),
    };
    this.audio = {
      setMuted: (id, muted) => this.#request(`/panels/${encodeURIComponent(id)}/audio`, { method: "PUT", body: { muted } }),
      playCue: (id) => this.#request(`/audio/cues/${encodeURIComponent(id)}/play`, { method: "POST" }),
    };
    this.events = { subscribe: (options) => this.#events(options) };
  }

  open(request) { return this.#request("/windows", { method: "POST", body: request }); }
  listProfiles() { return this.#request("/profiles"); }
  createProfile(name) { return this.#request("/profiles", { method: "POST", body: { name } }); }

  openPanel(request) {
    return this.#request("/panels", { method: "POST", body: request });
  }

  #windowAction(action) {
    return this.#request("/window/actions", { method: "POST", body: { action } });
  }

  #panelAction(id, action, extra = {}) {
    return this.#request(`/panels/${encodeURIComponent(id)}/actions`, { method: "POST", body: { action, ...extra } });
  }

  async *#events({ signal, lastEventId } = {}) {
    const response = await this.fetch(`${this.baseUrl}/events`, {
      signal,
      headers: {
        Authorization: `Bearer ${this.token}`,
        Accept: "text/event-stream",
        ...(lastEventId ? { "Last-Event-ID": lastEventId } : {}),
      },
    });
    if (!response.ok) throw await responseError(response);
    if (!response.body) return;

    const stream = response.body.pipeThrough(new TextDecoderStream());
    let buffer = "";
    let data = [];
    for await (const chunk of stream) {
      buffer += chunk;
      let newline = buffer.indexOf("\n");
      while (newline !== -1) {
        const line = buffer.slice(0, newline).replace(/\r$/, "");
        buffer = buffer.slice(newline + 1);
        if (!line && data.length) {
          yield JSON.parse(data.join("\n"));
          data = [];
        } else if (line.startsWith("data:")) {
          data.push(line.slice(5).replace(/^ /, ""));
        }
        newline = buffer.indexOf("\n");
      }
    }
  }

  async #request(path, { method = "GET", body } = {}) {
    const response = await this.fetch(`${this.baseUrl}${path}`, {
      method,
      headers: { Authorization: `Bearer ${this.token}`, ...(body ? { "Content-Type": "application/json" } : {}) },
      ...(body ? { body: JSON.stringify(body) } : {}),
    });
    if (!response.ok) throw await responseError(response);
    return response.status === 204 ? undefined : response.json();
  }
}

/**
 * The documented entry point. `DockPanda.connect({ name })` returns a ready
 * {@link DockPandaClient} without any copy-pasted token:
 *
 * 1. inside DockPanda, on a connected origin, it uses `window.__DOCKPANDA__`;
 * 2. else it reuses the grant token saved under `dockpanda.grant`, after
 *    checking with `GET /capabilities` that it still works (a revoked grant is
 *    forgotten);
 * 3. else it asks: `POST /connect`, then polls until the user answers in
 *    DockPanda. It rejects with `error.code` `denied`, `timeout`, `busy`,
 *    `unavailable` or `aborted`. `scopes` asks for extra permissions (for example
 *    `apps.launch`); a saved grant that lacks one is not reused, so the user is asked.
 */
export class DockPanda {
  static async connect({
    name,
    scopes = [],
    baseUrl = DEFAULT_BASE_URL,
    fetch: fetchImpl = (...args) => globalThis.fetch(...args),
    scope = globalThis,
    storage,
    timeoutMs = 180_000,
    pollDelayMs = 250,
    signal,
  } = {}) {
    const bridge = scope?.__DOCKPANDA__;
    if (bridge && typeof bridge.token === "string") return DockPandaClient.fromWindow(scope, { fetch: fetchImpl });
    if (typeof name !== "string" || !name.trim()) throw new TypeError("connect() needs the name of your app");
    const base = baseUrl.replace(/\/$/, "");
    const store = storage ?? browserStorage(scope);

    if (!Array.isArray(scopes) || scopes.some((scope) => typeof scope !== "string")) throw new TypeError("connect() scopes must be a list of strings");
    const wanted = [...new Set(scopes)];
    // A saved grant is reused only when it already carries every scope this app asks for.
    const saved = readGrant(store, wanted);
    if (saved) {
      const client = new DockPandaClient({ baseUrl: base, token: saved, fetch: fetchImpl });
      try {
        await client.capabilities.get();
        return client;
      } catch (error) {
        if (error.status !== 401 && error.status !== 403) throw withCode(error, "unavailable");
        forgetGrant(store); // revoked, or the master token was replaced: ask again
      }
    }

    const token = await requestGrant({ base, name: name.trim(), scopes: wanted, fetchImpl, scope, timeoutMs, pollDelayMs, signal });
    try { store?.setItem(GRANT_KEY, JSON.stringify({ token, scopes: wanted })); } catch { /* storage may be blocked: the app asks again next time */ }
    return new DockPandaClient({ baseUrl: base, token, fetch: fetchImpl });
  }
}

function browserStorage(scope) {
  try { return scope?.localStorage ?? undefined; } catch { return undefined; }
}
function readGrant(store, wanted = []) {
  try {
    const saved = JSON.parse(store?.getItem(GRANT_KEY) ?? "null");
    const have = Array.isArray(saved?.scopes) ? saved.scopes : [];
    return wanted.every((scope) => have.includes(scope)) ? saved?.token || undefined : undefined;
  } catch { return undefined; }
}
function forgetGrant(store) {
  try { store?.removeItem(GRANT_KEY); } catch { /* nothing to forget */ }
}
function withCode(error, fallback) {
  if (!error.code || error.code === "request_failed") error.code = fallback;
  return error;
}
function codeError(code, message) {
  const error = new Error(message);
  error.code = code;
  return error;
}

async function requestGrant({ base, name, scopes, fetchImpl, scope, timeoutMs, pollDelayMs, signal }) {
  const call = async (path, init) => {
    try {
      return await fetchImpl(`${base}${path}`, { ...init, signal });
    } catch (cause) {
      if (signal?.aborted) throw codeError("aborted", "connect() was aborted");
      throw codeError("unavailable", `DockPanda is not reachable: ${cause?.message ?? cause}`);
    }
  };
  const inBrowser = typeof scope?.location?.origin === "string" && scope.location.origin !== "null";
  const asked = await call("/connect", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    // A browser page is identified by its Origin header; a script says it is local.
    body: JSON.stringify({ name, ...(inBrowser ? {} : { kind: "local" }), ...(scopes.length ? { scopes } : {}) }),
  });
  if (!asked.ok) {
    const error = await responseError(asked);
    if (error.code === "recently_denied") throw codeError("denied", "The user denied this app recently, so it cannot ask again yet");
    if (error.code === "request_pending") throw codeError("busy", "Another app is waiting for the user's answer");
    throw error;
  }
  const { requestId } = await asked.json();
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    const polled = await call(`/connect/${encodeURIComponent(requestId)}`, { method: "GET" });
    if (polled.status === 404) break; // the request expired on DockPanda's side
    if (!polled.ok) throw await responseError(polled);
    const answer = await polled.json();
    if (answer.status === "allowed" && typeof answer.token === "string") return answer.token;
    if (answer.status === "denied") throw codeError("denied", "The user denied the connection");
    if (answer.status === "allowed") throw codeError("request_failed", "The token was already collected");
    // `pending` after the server's own 25 second wait: poll again.
    if (pollDelayMs > 0) await new Promise((resolve) => setTimeout(resolve, pollDelayMs));
  }
  throw codeError("timeout", "The user did not answer in time");
}

function definedOnly(values) {
  return Object.fromEntries(Object.entries(values).filter(([, value]) => value !== undefined));
}

async function responseError(response) {
  let payload;
  try {
    payload = await response.json();
  } catch {
    // Proxies and older servers can reply without the API error envelope.
  }
  const error = new Error(payload?.error?.message ?? `DockPanda API returned ${response.status}`);
  error.code = payload?.error?.code ?? "request_failed";
  error.status = response.status;
  // `invalid_manifest` lists every problem as { pointer, message }.
  if (Array.isArray(payload?.error?.details)) error.details = payload.error.details;
  return error;
}
