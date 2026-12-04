/** Authenticated client for DockPanda's local loopback API. Keep the token in trusted local code. */
export class DockPandaClient {
  /**
   * Builds a client from the bridge DockPanda injects into a dashboard page
   * (`window.__DOCKPANDA__`). It exists only in a page opened by a shortcut
   * marked `dashboard: true` whose origin is paired, so nothing is copy-pasted.
   */
  static fromWindow(scope = globalThis, options = {}) {
    const bridge = scope?.__DOCKPANDA__;
    if (!bridge || typeof bridge.token !== "string") {
      throw new Error("The DockPanda bridge is not available: open this page from a dashboard shortcut on a paired website");
    }
    return new DockPandaClient({ baseUrl: bridge.endpoint, token: bridge.token, ...options });
  }

  constructor({ baseUrl = "http://127.0.0.1:19340/v1", token, fetch: fetchImpl = (...args) => globalThis.fetch(...args) }) {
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
    };
    this.origins = {
      list: () => this.#request("/origins"),
      set: (origins) => this.#request("/origins", { method: "PUT", body: { origins } }),
    };
    this.apps = {
      list: () => this.#request("/apps"),
      inspect: (url) => this.#request("/apps/inspect", { method: "POST", body: { url } }),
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
  return error;
}
