/**
 * Returns the bridge DockPanda injects into pages it opens (`window.dockpanda`), or
 * undefined in an ordinary browser or in Node. There is no endpoint and no token:
 * DockPanda knows the page by its origin and the user manages that in settings.
 */
function bridgeOf(scope) {
  let bridge;
  try { bridge = scope?.dockpanda; } catch { return undefined; }
  return bridge && bridge.available === true && typeof bridge.call === "function" ? bridge : undefined;
}

function codeError(code, message) {
  const error = new Error(message);
  error.code = code;
  return error;
}

/** Client for the DockPanda a page runs in. Every call is a named operation sent through the host bridge. */
export class DockPandaClient {
  /** Builds a client from the bridge of the current page; throws `unavailable` when there is none. */
  static fromWindow(scope = globalThis) {
    const bridge = bridgeOf(scope);
    if (!bridge) throw codeError("unavailable", "The DockPanda SDK works only in pages opened inside DockPanda");
    return new DockPandaClient({ bridge });
  }

  constructor({ bridge } = {}) {
    if (!bridge || typeof bridge.call !== "function") throw new TypeError("A DockPanda bridge is required");
    this.bridge = bridge;
    this.available = true;
    const call = (op, args) => this.#call(op, args);
    const byId = (id) => ({ path: { id } });
    this.capabilities = { get: () => call("capabilities.get") };
    this.profiles = { list: () => call("profiles.list"), create: (name) => call("profiles.create", { body: { name } }) };
    this.shortcuts = {
      list: () => call("shortcuts.list"),
      create: (shortcut) => call("shortcuts.create", { body: shortcut }),
      update: (id, shortcut) => call("shortcuts.update", { path: { id }, body: shortcut }),
      remove: (id) => call("shortcuts.remove", byId(id)),
      open: (id, options) => call("shortcuts.open", { path: { id }, ...(options === undefined ? {} : { body: options }) }),
      // Profiles of one app, like a browser's: `addProfile(id, { name })` makes a new one, `{ profile }` attaches an existing one.
      // `open(id, { profile })` opens with one of them (the default when left out) and never changes the default.
      addProfile: (id, profile) => call("shortcuts.addProfile", { path: { id }, body: profile }),
      removeProfile: (id, profileId) => call("shortcuts.removeProfile", { path: { id, profileId } }),
      createFromTemplate: (templateId, overrides) => call("shortcuts.createFromTemplate", { body: overrides === undefined ? { templateId } : { templateId, overrides } }),
      createDesktopShortcut: (id) => call("shortcuts.createDesktopShortcut", byId(id)),
    };
    this.settings = { get: () => call("settings.get"), set: (settings) => call("settings.set", { body: settings }) };
    // One declarative manifest per shortcut (`dockpanda.manifest/v1`). `set` replaces it, `patch` is a JSON merge patch.
    this.manifest = {
      get: (id) => call("manifest.get", byId(id)),
      set: (id, manifest) => call("manifest.set", { path: { id }, body: manifest }),
      patch: (id, partial) => call("manifest.patch", { path: { id }, body: partial }),
      validate: (manifest) => call("manifest.validate", { body: manifest }),
      // The JSON Schema of a manifest: titles, descriptions, defaults, enums and x-widget hints for every field.
      schema: () => call("manifest.schema"),
    };
    this.templates = { list: () => call("templates.list") };
    // The look of the DockPanda shell. `set` replaces the whole theme; `reset` restores the built-in look.
    this.theme = {
      get: () => call("theme.get"),
      set: (theme = {}) => call("theme.set", { body: theme }),
      reset: () => call("theme.reset"),
    };
    this.apps = {
      list: () => call("apps.list"),
      inspect: (url) => call("apps.inspect", { body: { url } }),
    };
    // The OS apps installed on this computer. Both calls are sensitive: the user is asked once per site (Allow / Deny).
    // A launch names a catalog id from `list`, never a path. A Deny rejects with `error.code === "permission_denied"`.
    this.installedApps = {
      list: () => call("installedApps.list"),
      launch: (id) => call("installedApps.launch", byId(id)),
    };
    this.windows = { listNative: (appId) => call("apps.windows", byId(appId)) };
    this.panels = {
      list: () => call("panels.list"),
      // `{ nativeWindow }` embeds a desktop app window from `windows.listNative`
      // (Windows); otherwise `{ url }` opens a page.
      // `chrome` (page panels) makes Panda draw a header inside the panel's own webview: `{ title, buttons: [{ id, label, icon }], theme, script }`.
      open: ({ url, nativeWindow, profile, x, y, width, height, visible, chrome } = {}) => this.openPanel(nativeWindow !== undefined
        ? { nativeWindow, ...definedOnly({ x, y, width, height, visible, chrome }) }
        : { target: { type: "web", url }, ...definedOnly({ profile, x, y, width, height, visible, chrome }) }),
      navigate: (id, url) => this.#panelAction(id, "navigate", { url }),
      back: (id) => this.#panelAction(id, "back"),
      forward: (id) => this.#panelAction(id, "forward"),
      reload: (id) => this.#panelAction(id, "reload"),
      stop: (id) => this.#panelAction(id, "stop"),
      // While a canvas is panned or zoomed, `beginGesture()` swaps the placed panels for lightweight placeholders that
      // follow `setLayout` (one update per frame); `endGesture()` puts the real webviews back. Both answer
      // `{ active, timeoutMs }`. The host ends a gesture by itself after `timeoutMs` without an update.
      beginGesture: () => call("panels.beginGesture"),
      endGesture: () => call("panels.endGesture"),
      getLayout: () => call("panels.getLayout"),
      setLayout: (layout) => call("panels.setLayout", { body: layout }),
      focus: (id) => this.#panelAction(id, "focus"),
      hide: (id) => this.#panelAction(id, "hide"),
      show: (id) => this.#panelAction(id, "show"),
      maximize: (id) => this.#panelAction(id, "maximize"),
      freeze: (id) => this.#panelAction(id, "freeze"),
      unfreeze: (id) => this.#panelAction(id, "unfreeze"),
      close: (id) => this.#panelAction(id, "close"),
    };
    const windowAction = (action) => call("window.action", { body: { action } });
    this.window = {
      get: () => call("window.get"),
      minimize: () => windowAction("minimize"),
      maximize: () => windowAction("maximize"),
      unmaximize: () => windowAction("unmaximize"),
      restore: () => windowAction("restore"),
      hide: () => windowAction("hide"),
      show: () => windowAction("show"),
      focus: () => windowAction("focus"),
      close: () => windowAction("close"),
      quit: () => windowAction("quit"),
      setAlwaysOnTop: (enabled) => call("window.setAlwaysOnTop", { body: { enabled } }),
      setSize: (width, height) => call("window.setSize", { body: { width, height } }),
      setPosition: (x, y) => call("window.setPosition", { body: { x, y } }),
      setFullscreen: (enabled) => call("window.setFullscreen", { body: { enabled } }),
    };
    this.notifications = {
      getPermission: (id) => call("notifications.getPermission", byId(id)),
      requestPermission: (id) => call("notifications.requestPermission", byId(id)),
      setPolicy: (id, delivery) => call("notifications.setPolicy", { path: { id }, body: { delivery } }),
    };
    this.audio = {
      setMuted: (id, muted) => call("audio.setMuted", { path: { id }, body: { muted } }),
      playCue: (id) => call("audio.playCue", byId(id)),
    };
    this.events = { subscribe: (options) => this.#events(options) };
    // Can the app's server be reached? `get()` answers { state: "online" | "connecting" | "offline", online, hint }:
    // "connecting" means the device has a network but the server is not answering (VPN down, server restarting),
    // "offline" means no network. `onChange(handler)` calls the handler on every change and returns a function that stops it.
    this.network = {
      get: () => call("network.get"),
      onChange: (handler) => {
        const controller = new AbortController();
        (async () => {
          try {
            for await (const event of this.#events({ signal: controller.signal })) {
              if (event.type === "network.changed") handler(event.payload);
            }
          } catch { /* the stream ended: nothing more to report */ }
        })();
        return () => controller.abort();
      },
    };
  }

  open(request) { return this.#call("windows.open", { body: request }); }
  listProfiles() { return this.#call("profiles.list"); }
  createProfile(name) { return this.#call("profiles.create", { body: { name } }); }
  openPanel(request) { return this.#call("panels.open", { body: request }); }

  #panelAction(id, action, extra = {}) {
    return this.#call("panels.action", { path: { id }, body: { action, ...extra } });
  }

  /**
   * Events as an async iterable. The bridge has no stream, so this long-polls
   * `events.poll` and resumes from the last event it delivered.
   */
  async *#events({ signal, lastEventId } = {}) {
    let last = lastEventId;
    while (!signal?.aborted) {
      const { events } = await this.#call("events.poll", { body: { ...(last ? { lastEventId: last } : {}), waitMs: 25_000 } });
      for (const event of events) {
        if (signal?.aborted) return;
        last = event.id;
        yield event;
      }
    }
  }

  async #call(op, args) {
    try {
      return await this.bridge.call(op, args ?? {});
    } catch (error) {
      if (error && typeof error === "object") {
        if (!error.code) error.code = "request_failed";
        throw error;
      }
      throw codeError("request_failed", String(error));
    }
  }
}

/**
 * The documented entry point. Inside a page DockPanda opened, `DockPanda.connect()`
 * returns a ready {@link DockPandaClient}; anywhere else (an ordinary browser, Node)
 * it rejects with `error.code` `unavailable`, and `DockPanda.available` is `false`.
 * Nothing is paired and no token is handled: the page is known by its origin, the
 * the first use shows one Allow / Don't allow card for the site, and the user can flip
 * the decision with "This site" in the ⋯ menu.
 */
export class DockPanda {
  /** True in a page DockPanda opened, false everywhere else. */
  static get available() { return bridgeOf(globalThis) !== undefined; }

  /** The device's own network state (the browser's `navigator.onLine`); use `network.get()` for the app's server. */
  static get online() { return globalThis.navigator?.onLine !== false; }

  static async connect({ scope = globalThis } = {}) {
    return DockPandaClient.fromWindow(scope);
  }
}

function definedOnly(values) {
  return Object.fromEntries(Object.entries(values).filter(([, value]) => value !== undefined));
}
