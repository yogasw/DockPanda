export interface OpenWindowRequest { url: string; profile?: string }
export interface OpenedWindow { windowId: string; profile: string }
export interface Profile { id: string; name: string }
export interface ApiError { error: { code: string; message: string } }
export interface Capability { available: boolean; reason?: string }
export interface ShortcutInput {
  name: string;
  /** Required for web shortcuts; leave out for `kind: "native"`. */
  url?: string;
  /** `"web"` (default) opens `url` in a page panel. `"native"` embeds a desktop app window found through `native` (Windows only). */
  kind?: "web" | "native";
  /** Which program and window a native shortcut reopens (launching the program when it is not running). */
  native?: NativeTarget;
  profile?: string;
  fullscreen?: boolean;
  iconId?: string;
  dashboard?: boolean;
  /** Site icon as a base64 `data:` URL (png, svg, webp or ico, at most 256 KB). */
  icon?: string;
  /** `#rgb` or `#rrggbb`. */
  themeColor?: string;
  /** Open as an installed app: no address bar where the host supports it. */
  standalone?: boolean;
  /** Show the address bar for this app in the built-in shell. Default `false`: an app opens without one. */
  showAddressBar?: boolean;
  /** Create a profile of its own (`app-<name>`) for this shortcut. Cannot be combined with `profile`. */
  isolated?: boolean;
}
/** On update, `icon` and `themeColor` also accept `null` to clear them, `isolated: true` moves the shortcut to a new profile of its own and `profile` moves it to an existing one. */
export type ShortcutUpdate = Omit<Partial<ShortcutInput>, "icon" | "themeColor"> & { icon?: string | null; themeColor?: string | null };
/** The program a native shortcut reopens, and an optional part of the window title to tell its windows apart. */
export interface NativeTarget { exePath: string; windowTitle?: string }
export interface Shortcut {
  id: string;
  name: string;
  /** Empty for native shortcuts. */
  url: string;
  kind: "web" | "native";
  native?: NativeTarget;
  /** The app's default profile: what opens when no other is chosen. */
  profileId: string;
  /** Every profile the app holds (always includes `profileId`). Choose one with `shortcuts.open(id, { profile })`. */
  profileIds: string[];
  fullscreen: boolean;
  iconId: string | null;
  dashboard: boolean;
  icon: string | null;
  themeColor: string | null;
  standalone: boolean;
  showAddressBar: boolean;
  /** The shortcut's app manifest (the fields above mirror it). Present once the state has been read by a manifest-aware DockPanda. */
  manifest?: Manifest;
}

/** Display options of an app in the built-in shell. `standalone`, `addressBar`, `fullscreen` and `startMinimized` default to `false`; the chrome options (`autoHide*`, `revealOnEdge`, `hideWindowControls`, `hidePanelIcons`) default to `true` when a manifest leaves them out. */
export interface ManifestDisplay {
  standalone: boolean;
  addressBar: boolean;
  fullscreen: boolean;
  /** Hides the rail until the pointer touches the left edge (bottom edge on narrow windows). */
  autoHideSidebar: boolean;
  /** Hides the header until the pointer touches the top edge. */
  autoHideHeader: boolean;
  /** Brings an auto-hidden rail or header back when the pointer rests on its edge. Off: only the keyboard does. */
  revealOnEdge: boolean;
  /** Hides the custom title bar's window buttons until the header is revealed (fullscreen hides them too). F11 brings them back. */
  hideWindowControls: boolean;
  /** Hides the back, forward, reload and menu buttons until the header is revealed. Alt+F opens the menu, F11 brings them back. */
  hidePanelIcons: boolean;
  startMinimized: boolean;
}
/** `reload`, `back`, `forward`, `fullscreen`, `toggleSidebar`, `toggleHeader`, `focusAddress`, `openDevtools` or `navigate:<path>`. */
export type ManifestAction = "reload" | "back" | "forward" | "fullscreen" | "toggleSidebar" | "toggleHeader" | "focusAddress" | "openDevtools" | `navigate:/${string}`;
export interface ManifestKeyBinding { key: string; action: ManifestAction }
export interface ManifestWindow {
  width?: number;
  height?: number;
  closeToTray: boolean;
  /** Browser-like page zoom in the app's panel (touchpad pinch, Ctrl+wheel, Ctrl+plus/minus, Ctrl+0). Defaults to `true`. */
  pinchZoom: boolean;
  /** Keep an offline copy of the app's start page and static files so it still opens while its server is unreachable. Defaults to `true`. */
  offlineCache: boolean;
}
/** A `dockpanda.manifest/v1` document as the server returns it: every default is filled in. Unknown top-level keys are kept. */
export interface Manifest {
  schema: "dockpanda.manifest/v1";
  name: string;
  /** Absent for a native shortcut. */
  url?: string;
  native?: NativeTarget;
  description?: string;
  /** An http(s) URL or a base64 `data:` image URL. */
  icon?: string;
  iconId?: string;
  themeColor?: string;
  /** The profile's name. */
  profile?: string;
  /** Only returned as `true` when written with it; a stored manifest names the profile instead. */
  isolated?: boolean;
  dashboard?: boolean;
  display: ManifestDisplay;
  shortcuts: ManifestKeyBinding[];
  window: ManifestWindow;
  /** Applied only while this app is focused. */
  theme?: Theme;
  permissions: string[];
  extensions?: Record<string, unknown>;
  [unknownKey: string]: unknown;
}
/** What you may send: only `name` and `url` (or `native`) are required. `set` replaces the whole manifest. */
export type ManifestInput = {
  schema?: "dockpanda.manifest/v1";
  name: string;
  url?: string;
  native?: NativeTarget;
  description?: string;
  icon?: string;
  iconId?: string;
  themeColor?: string;
  profile?: string;
  isolated?: boolean;
  dashboard?: boolean;
  display?: Partial<ManifestDisplay>;
  shortcuts?: ManifestKeyBinding[];
  window?: Partial<ManifestWindow>;
  theme?: ThemeInput;
  permissions?: string[];
  extensions?: Record<string, unknown>;
  [unknownKey: string]: unknown;
};
/** JSON merge patch (RFC 7396): objects merge, `null` removes a key, arrays replace. */
export type ManifestPatch = { [key: string]: unknown };
export interface ManifestProblem { pointer: string; message: string }
export interface ManifestValidation {
  valid: boolean;
  errors: ManifestProblem[];
  warnings: ManifestProblem[];
  /** The manifest as it would be stored, when valid. */
  manifest?: Manifest;
}
/** The manifest JSON Schema, as served by `GET /v1/manifest/schema`. */
export type ManifestSchema = { [keyword: string]: unknown };
export interface ManifestTemplate { id: string; name: string; description: string; manifest: ManifestPatch }
/** An app manifest changed, from the API or the shell's manifest editor. */
export type ManifestChangedEvent = GlobalEventBase<"shortcut.manifest.changed", { shortcutId: string; manifest: Manifest }>;
/** What `apps.inspect` found at a site. Without a manifest, `name` is the page title and `hasManifest` is false. */
export interface AppInspection {
  /** The page URL after redirects. */
  url: string;
  name: string;
  shortName: string | null;
  startUrl: string;
  scope: string | null;
  display: string | null;
  themeColor: string | null;
  backgroundColor: string | null;
  /** Best icon as a `data:` URL, or null when none could be loaded. */
  icon: string | null;
  hasManifest: boolean;
}
export type PanelTarget =
  | { type: "web"; url: string }
  | { type: "native"; nativeWindow: string };
/** Where a new panel goes, in logical pixels inside the launcher window. x, y, width and height go together. */
export interface PanelPlacement { x?: number; y?: number; width?: number; height?: number; visible?: boolean }
/** A button in a panel's header. A click is reported as a `chrome.button` event. */
export interface ChromeButton {
  /** 1 to 64 characters, unique within the header. */
  id: string;
  /** Up to 64 characters. A button needs a label or an icon. */
  label?: string;
  /** A built-in icon (`back`, `forward`, `reload`, `close`, `menu`, `pin`, `settings`, `plus`) or a short glyph. */
  icon?: string;
}
/**
 * The window header Panda draws inside a page panel's own webview, so header and content are one component and move
 * together. Dragging the header moves the panel on the host (`panel.moved`, `panel.resized`); its menu has Freeze and
 * Unfreeze. Needs the `panelChrome` capability.
 */
export interface PanelChrome {
  /** Up to 200 characters. Defaults to the page's document title. */
  title?: string;
  /** At most 16 buttons. */
  buttons?: ChromeButton[];
  /** Defaults to `"auto"` (the page's color scheme). */
  theme?: "auto" | "light" | "dark";
  /** At most 64 KB of JavaScript that runs once the header exists, as a function body of `(header, emit)`: `header` is the header bar element, `emit(id)` reports a `chrome.button` event. Add CSS with a `<style>` element appended to `header`. */
  script?: string;
}
/** Give `target` (a page) or `nativeWindow` (an app window id from `windows.listNative`). */
export interface OpenPanelRequest extends PanelPlacement { target?: PanelTarget; nativeWindow?: string; profile?: string; slotId?: string; chrome?: PanelChrome }
export interface OpenWebPanelOptions extends PanelPlacement { url: string; profile?: string; chrome?: PanelChrome }
/** Embeds a desktop app window (Windows only). Closing the panel releases the window; the app keeps running. */
export interface OpenNativePanelOptions extends PanelPlacement { nativeWindow: string }
export interface Panel {
  panelId: string;
  /** `"native"` panels show a desktop app window; their `url` is empty. */
  kind: "web" | "native";
  /** The embedded window id (native panels). */
  nativeWindow?: string;
  url: string;
  profileId: string;
  profile: string;
  visible: boolean;
  title: string;
}
/** What `window.dockpanda` holds in a page opened inside DockPanda. Use {@link DockPanda.connect} instead of calling it directly. */
export interface DockPandaBridge {
  readonly available: true;
  readonly version: string;
  call(operation: string, args?: { path?: Record<string, string>; body?: unknown }): Promise<unknown>;
}
/**
 * `error.code` values every call can reject with, besides the code of the operation itself:
 * `permission_denied` (the user chose Don't allow, or blocked the site later),
 * `permission_timeout` (nobody answered the card), `origin_unsupported`, `unknown_operation`,
 * `invalid_arguments`, `unavailable` (not inside DockPanda), `timeout`.
 */
export type BridgeErrorCode = "permission_denied" | "permission_timeout" | "origin_unsupported" | "unknown_operation" | "invalid_arguments" | "unavailable" | "timeout";
/** What `beginGesture` and `endGesture` answer. */
export interface PanelGesture {
  /** Whether a gesture is active after the call. */
  active: boolean;
  /** How long the host waits for the next `setLayout` (or `beginGesture`) before it ends the gesture itself. */
  timeoutMs: number;
}
export interface Layout {
  revision: number;
  /** `zoom` (0.25 to 5, optional) sets the page zoom of the panel; ask `capabilities` for `panelZoom` first. */
  items: Array<{ id: string; x: number; y: number; width: number; height: number; z: number; visible: boolean; zoom?: number }>;
}
/** A top-level window of a running app. Ids only live as long as the window. Rect is in physical screen pixels. */
export interface NativeWindow { id: string; title: string; class: string; rect: { x: number; y: number; width: number; height: number } }
/** A running program with at least one window that can be embedded. */
export interface NativeApp { id: string; name: string; exePath: string; windowCount: number }
export type NotificationPermission = "granted" | "denied" | "prompt";
export type NotificationDelivery = "os" | "dashboard" | "silent";
interface EventBase<Type extends string, Payload> {
  id: string;
  type: Type;
  timestamp: number;
  profileId: string;
  panelId: string;
  payload: Payload;
}
/** Events about the launcher window or the backend carry no `profileId` or `panelId`. */
interface GlobalEventBase<Type extends string, Payload> {
  id: string;
  type: Type;
  timestamp: number;
  payload: Payload;
}
export type PanelChangedEvent = EventBase<"panel.changed", { action: string }>;
export type PanelClosedEvent = EventBase<"panel.closed", { action: "closed" }>;
/** A panel committed a navigation (not sent for history.pushState changes). */
export type PanelNavigatedEvent = EventBase<"panel.navigated", { url: string }>;
/** A panel's document title changed. */
export type PanelTitleEvent = EventBase<"panel.title", { title: string }>;
/** A page asked for a new window; open it as a tab. DockPanda has already denied the native popup. */
export type PanelNewWindowEvent = EventBase<"panel.newWindow", { url: string; disposition: "tab" }>;
/** The launcher window. Sizes and positions are logical pixels. */
export interface WindowState {
  fullscreen: boolean;
  maximized: boolean;
  minimized: boolean;
  visible: boolean;
  focused: boolean;
  alwaysOnTop: boolean;
  size: { width: number; height: number };
  position: { x: number; y: number };
}
export type WindowAction = "minimize" | "maximize" | "unmaximize" | "restore" | "hide" | "show" | "focus" | "close" | "quit";
/** A button of a panel's header was clicked. `id` is the panel id, `button` the button id. */
export type ChromeButtonEvent = EventBase<"chrome.button", { id: string; button: string }>;
/** The user moved a panel by its header. Logical pixels inside the launcher window. */
export type PanelMovedEvent = EventBase<"panel.moved", { x: number; y: number; width: number; height: number }>;
/** The user resized a panel by the grip of its header. Logical pixels. */
export type PanelResizedEvent = EventBase<"panel.resized", { x: number; y: number; width: number; height: number }>;
/** A canvas gesture began or ended. `reason` is `begin`, `end` or `timeout` (the host ended it after 2 s without an update). */
export type PanelsGestureEvent = GlobalEventBase<"panels.gesture", { active: boolean; reason: "begin" | "end" | "timeout" }>;
/** The window changed (resized, moved, focused, minimized, hidden). It belongs to no panel: `panelId` is empty. */
export type WindowStateEvent = EventBase<"window.state", WindowState>;
/** Desktop behavior of the launcher. Both options need the system tray icon. */
export interface Settings {
  /** Closing the main window hides it to the tray instead of quitting. */
  closeToTray: boolean;
  /** The window stays in the tray when DockPanda starts. */
  startMinimized: boolean;
}

/** Which color scheme the shell uses; `system` follows the OS preference. */
export type ThemeMode = "light" | "dark" | "system";
/**
 * The look of the DockPanda shell. `tokens` maps CSS custom properties of the shell
 * (`--accent`, `--bg`, ...; see the theme token reference) to values. `css` is an extra
 * stylesheet of at most 32 KB. Every key is optional when you set a theme: a missing
 * `mode` is `"system"` and missing `tokens` is `{}`, because `set` replaces the whole theme.
 */
export interface Theme {
  mode: ThemeMode;
  tokens: Record<string, string>;
  css?: string;
}
export type ThemeInput = Partial<Theme>;

/** A panel's unread count changed. Taken from a title like `(3) Inbox` or `[3] Inbox`; 0 when the prefix is gone. Sent on change only. */
export type PanelBadgeEvent = EventBase<"panel.badge", { count: number }>;
/** A page in a panel showed a web `Notification`. The page still receives its own notification. */
export type PanelNotificationEvent = EventBase<"panel.notification", { title: string; body: string }>;
/** The launcher window entered or left fullscreen. `enabled` is the actual state. */
export type WindowFullscreenEvent = GlobalEventBase<"window.fullscreen", { enabled: boolean }>;
/** The feature set changed; call `capabilities.get()` again. */
export type CapabilitiesChangedEvent = GlobalEventBase<"capabilities.changed", { reason: string }>;
/** The shell theme was set or reset (by an app or from the shell's menu). `payload` is the stored theme. */
export type ThemeChangedEvent = GlobalEventBase<"theme.changed", Theme>;
/** The connection to the app's server changed. `connecting`: the device is online but the server does not answer (check the VPN or the server). */
export type NetworkState = { state: "online" | "connecting" | "offline"; online: boolean; hint: string };
export type NetworkChangedEvent = GlobalEventBase<"network.changed", NetworkState>;
export type DockPandaEvent =
  | NetworkChangedEvent
  | WindowStateEvent
  | PanelChangedEvent
  | PanelClosedEvent
  | PanelNavigatedEvent
  | PanelTitleEvent
  | PanelNewWindowEvent
  | ChromeButtonEvent
  | PanelMovedEvent
  | PanelResizedEvent
  | PanelsGestureEvent
  | PanelBadgeEvent
  | PanelNotificationEvent
  | WindowFullscreenEvent
  | CapabilitiesChangedEvent
  | ThemeChangedEvent
  | ManifestChangedEvent;

/** The kind of an installed app: a Windows Start Menu shortcut or registered App Path, a macOS bundle, a Linux desktop entry. */
export type InstalledAppKind = "start-menu" | "app-path" | "bundle" | "desktop";
export interface InstalledApp {
  /** Stable for one source path (`app_` and 16 hex digits). Pass it to `installedApps.launch`. */
  id: string;
  name: string;
  /** A small PNG `data:` URL when the scan found an icon; absent otherwise. */
  icon?: string;
  kind: InstalledAppKind;
}
export declare class DockPanda {
  /** True in a page DockPanda opened; false in an ordinary browser or Node, where every call would reject with `unavailable`. */
  static readonly available: boolean;
  /** The device's own network state (`navigator.onLine`). Use `client.network.get()` for the app's server. */
  static readonly online: boolean;
  /** Returns a ready client. Rejects with `error.code` `unavailable` outside DockPanda. No name, token or endpoint is needed. */
  static connect(options?: { scope?: object }): Promise<DockPandaClient>;
}
export declare class DockPandaClient {
  /** Builds a client from `scope.dockpanda`; throws an error with code `unavailable` when it is missing. */
  static fromWindow(scope?: { dockpanda?: DockPandaBridge }): DockPandaClient;
  constructor(options: { bridge: Pick<DockPandaBridge, "call"> });
  readonly available: true;
  open(request: OpenWindowRequest): Promise<OpenedWindow>;
  listProfiles(): Promise<Profile[]>;
  createProfile(name: string): Promise<Profile>;
  openPanel(request: OpenPanelRequest): Promise<Panel>;
  capabilities: { get(): Promise<{ apiVersion: 1; features: Record<string, Capability> }> };
  profiles: { list(): Promise<Profile[]>; create(name: string): Promise<Profile> };
  shortcuts: {
    list(): Promise<Shortcut[]>;
    create(shortcut: ShortcutInput): Promise<Shortcut>;
    update(id: string, shortcut: ShortcutUpdate): Promise<Shortcut>;
    remove(id: string): Promise<void>;
    /**
     * Opens the app. `profile` is the name of one of the app's profiles (the default when left out); an app open in
     * another profile stays as it is. Rejects with `profile_not_in_app` (400) or `profile_not_found` (404).
     */
    open(id: string, options?: { url?: string; profile?: string }): Promise<OpenedWindow>;
    /** Gives the app another profile: a new one by `name`, or an existing one by `profile`. Resolves with the updated shortcut. */
    addProfile(id: string, profile: { name: string } | { profile: string }): Promise<Shortcut>;
    /** Takes a profile off the app (its data stays). Rejects with `last_app_profile` (409) for the last one. */
    removeProfile(id: string, profileId: string): Promise<Shortcut>;
    /** Writes the OS shortcut that starts the app (desktop only). Resolves with the file's path. */
    createDesktopShortcut(id: string): Promise<{ path: string }>;
    /** Creates a shortcut from a built-in template. `overrides` is a merge patch on the template's manifest and must supply a `url`. */
    createFromTemplate(templateId: string, overrides?: ManifestPatch): Promise<Shortcut>;
  };
  /**
   * One declarative manifest per shortcut. `set` replaces it and `patch` merges into it; both reject with
   * `invalid_manifest` (`error.details` lists `{ pointer, message }`) and change nothing. `validate` is a dry run.
   */
  manifest: {
    get(id: string): Promise<Manifest>;
    set(id: string, manifest: ManifestInput): Promise<Manifest>;
    patch(id: string, partial: ManifestPatch): Promise<Manifest>;
    validate(manifest: ManifestInput): Promise<ManifestValidation>;
    /** The manifest's JSON Schema (draft 2020-12) with `title`, `description`, `default`, `enum`, `x-group` and `x-widget` on every field. A field that is not in it is still stored and returned. */
    schema(): Promise<ManifestSchema>;
  };
  templates: { list(): Promise<{ templates: ManifestTemplate[] }> };
  /** Desktop only: `unsupported_capability` on mobile. Keys you leave out keep their value. */
  settings: { get(): Promise<Settings>; set(settings: Partial<Settings>): Promise<Settings> };
  /**
   * The look of the DockPanda shell, for any connected app. `set` replaces the whole theme and rejects
   * with `invalid_request` for a bad token name, a value with `;`, `{`, `}`, `url(` or `@import`, or a
   * stylesheet with an external `url()` or `@import`. `reset` restores the built-in look and returns it.
   */
  theme: { get(): Promise<Theme>; set(theme: ThemeInput): Promise<Theme>; reset(): Promise<Theme> };
  apps: {
    /** Running apps with embeddable windows (Windows only; other desktops reject with `unsupported_capability`). */
    list(): Promise<NativeApp[]>;
    /** Reads a site's Web App Manifest, title and icon (fetched by DockPanda, not the page). Rejects with `invalid_url` or `fetch_failed`. */
    inspect(url: string): Promise<AppInspection>;
  };
  installedApps: {
    /**
     * The OS apps installed on this computer, sorted by name. Like every function it needs the site to be allowed (`permission_denied` otherwise); 422 `unsupported_capability` on a system without a scanner. Check `capabilities.features.installedApps`.
     */
    list(): Promise<{ apps: InstalledApp[] }>;
    /**
     * Starts an app by an id from `list`. Resolves once the process is started (202), not when its window shows.
     * Rejects with `invalid_app_id` (400), `app_not_found` (404, list again), `permission_denied` (403) or `app_launch_failed`.
     */
    launch(id: string): Promise<{ launched: true; app: InstalledApp }>;
  };
  windows: {
    /** The windows of one running app from `apps.list`. Rejects with `app_not_found` (404) when it is no longer running. */
    listNative(appId: string): Promise<NativeWindow[]>;
  };
  panels: {
    list(): Promise<Panel[]>;
    open(options: OpenWebPanelOptions | OpenNativePanelOptions): Promise<Panel>;
    navigate(id: string, url: string): Promise<Panel>;
    back(id: string): Promise<Panel>;
    forward(id: string): Promise<Panel>;
    reload(id: string): Promise<Panel>;
    stop(id: string): Promise<Panel>;
    /**
     * Call before a canvas pan or zoom: the host hides the panels you placed behind lightweight placeholders (a themed box
     * with the title) that follow `setLayout`, coalesced to one update per animation frame. Idempotent; calling it again
     * keeps the gesture alive. Needs the `panelGesture` capability.
     */
    beginGesture(): Promise<PanelGesture>;
    /** Puts the real webviews back at the final layout. Idempotent. A gesture with no update for `timeoutMs` (2 s) ends by itself. */
    endGesture(): Promise<PanelGesture>;
    getLayout(): Promise<Layout>;
    setLayout(layout: Layout): Promise<Layout>;
    focus(id: string): Promise<Panel>;
    hide(id: string): Promise<Panel>;
    show(id: string): Promise<Panel>;
    maximize(id: string): Promise<Panel>;
    /** Hides a page panel and stops it: WebView2 suspends the page, other webviews pause its media. */
    freeze(id: string): Promise<Panel>;
    /** Shows a frozen panel again. */
    unfreeze(id: string): Promise<Panel>;
    close(id: string): Promise<Panel>;
  };
  /** Control of the launcher's own window. Desktop only: `unsupported_capability` on mobile. */
  window: {
    get(): Promise<WindowState>;
    minimize(): Promise<WindowState>;
    maximize(): Promise<WindowState>;
    unmaximize(): Promise<WindowState>;
    /** Shows the window again if it is hidden or minimized, and focuses it. */
    restore(): Promise<WindowState>;
    hide(): Promise<WindowState>;
    show(): Promise<WindowState>;
    focus(): Promise<WindowState>;
    /** Like the user clicking close: hides to the tray when `closeToTray` is on. */
    close(): Promise<WindowState>;
    /** Exits DockPanda. */
    quit(): Promise<WindowState>;
    setAlwaysOnTop(enabled: boolean): Promise<WindowState>;
    setSize(width: number, height: number): Promise<WindowState>;
    setPosition(x: number, y: number): Promise<WindowState>;
    setFullscreen(enabled: boolean): Promise<{ enabled: boolean }>;
  };
  notifications: {
    getPermission(id: string): Promise<{ permission: NotificationPermission }>;
    requestPermission(id: string): Promise<{ permission: NotificationPermission }>;
    setPolicy(id: string, delivery: NotificationDelivery): Promise<void>;
  };
  audio: { setMuted(id: string, muted: boolean): Promise<void>; playCue(id: string): Promise<void> };
  network: { get(): Promise<NetworkState>; onChange(handler: (state: NetworkState) => void): () => void };
  events: { subscribe(options?: { signal?: AbortSignal; lastEventId?: string }): AsyncIterable<DockPandaEvent> };
}
