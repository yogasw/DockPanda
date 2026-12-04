export interface OpenWindowRequest { url: string; profile?: string }
export interface OpenedWindow { windowId: string; profile: string }
export interface Profile { id: string; name: string }
export interface ApiError { error: { code: string; message: string } }
export interface Capability { available: boolean; reason?: string }
export interface ShortcutInput { name: string; url: string; profile?: string; fullscreen?: boolean; iconId?: string; dashboard?: boolean }
export interface Shortcut { id: string; name: string; url: string; profileId: string; fullscreen: boolean; iconId: string | null; dashboard: boolean }
export type PanelTarget =
  | { type: "web"; url: string }
  | { type: "native"; appId: string; nativeWindowId?: string };
/** Where a new panel goes, in logical pixels inside the launcher window. x, y, width and height go together. */
export interface PanelPlacement { x?: number; y?: number; width?: number; height?: number; visible?: boolean }
export interface OpenPanelRequest extends PanelPlacement { target: PanelTarget; profile?: string; slotId?: string }
export interface OpenWebPanelOptions extends PanelPlacement { url: string; profile?: string }
export interface Panel { panelId: string; url: string; profileId: string; profile: string; visible: boolean; title: string }
/** What `window.__DOCKPANDA__` holds on a dashboard page opened by DockPanda. */
export interface DockPandaBridge { readonly endpoint: string; readonly token: string; readonly version: string }
export interface Layout {
  revision: number;
  items: Array<{ id: string; x: number; y: number; width: number; height: number; z: number; visible: boolean }>;
}
export interface NativeWindow { id: string; title: string; actions: string[] }
export interface NativeApp { id: string; name: string; iconId: string }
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
export type PanelChangedEvent = EventBase<"panel.changed", { action: string }>;
export type PanelClosedEvent = EventBase<"panel.closed", { action: "closed" }>;
/** A panel committed a navigation (not sent for history.pushState changes). */
export type PanelNavigatedEvent = EventBase<"panel.navigated", { url: string }>;
/** A panel's document title changed. */
export type PanelTitleEvent = EventBase<"panel.title", { title: string }>;
/** A page asked for a new window; open it as a tab. DockPanda has already denied the native popup. */
export type PanelNewWindowEvent = EventBase<"panel.newWindow", { url: string; disposition: "tab" }>;
export type DockPandaEvent =
  | PanelChangedEvent
  | PanelClosedEvent
  | PanelNavigatedEvent
  | PanelTitleEvent
  | PanelNewWindowEvent;

/** Authenticated client for DockPanda's local loopback API. */
export declare class DockPandaClient {
  /** Builds a client from the bridge on a dashboard page; throws when `scope.__DOCKPANDA__` is missing. */
  static fromWindow(scope?: { __DOCKPANDA__?: DockPandaBridge }, options?: { fetch?: typeof fetch }): DockPandaClient;
  constructor(options: { baseUrl?: string; token: string; fetch?: typeof fetch });
  open(request: OpenWindowRequest): Promise<OpenedWindow>;
  listProfiles(): Promise<Profile[]>;
  createProfile(name: string): Promise<Profile>;
  openPanel(request: OpenPanelRequest): Promise<Panel>;
  capabilities: { get(): Promise<{ apiVersion: 1; features: Record<string, Capability> }> };
  profiles: { list(): Promise<Profile[]>; create(name: string): Promise<Profile> };
  shortcuts: {
    list(): Promise<Shortcut[]>;
    create(shortcut: ShortcutInput): Promise<Shortcut>;
    update(id: string, shortcut: Partial<ShortcutInput>): Promise<Shortcut>;
    remove(id: string): Promise<void>;
    open(id: string, options?: { url?: string }): Promise<OpenedWindow>;
  };
  /** Websites allowed to call the API from a browser page (CORS). */
  origins: { list(): Promise<{ origins: string[] }>; set(origins: string[]): Promise<{ origins: string[] }> };
  apps: { list(): Promise<NativeApp[]> };
  windows: { listNative(appId: string): Promise<NativeWindow[]> };
  panels: {
    list(): Promise<Panel[]>;
    open(options: OpenWebPanelOptions): Promise<Panel>;
    navigate(id: string, url: string): Promise<Panel>;
    back(id: string): Promise<Panel>;
    forward(id: string): Promise<Panel>;
    reload(id: string): Promise<Panel>;
    stop(id: string): Promise<Panel>;
    getLayout(): Promise<Layout>;
    setLayout(layout: Layout): Promise<Layout>;
    focus(id: string): Promise<Panel>;
    hide(id: string): Promise<Panel>;
    show(id: string): Promise<Panel>;
    maximize(id: string): Promise<Panel>;
    close(id: string): Promise<Panel>;
  };
  window: { setFullscreen(enabled: boolean): Promise<{ enabled: boolean }> };
  notifications: {
    getPermission(id: string): Promise<{ permission: NotificationPermission }>;
    requestPermission(id: string): Promise<{ permission: NotificationPermission }>;
    setPolicy(id: string, delivery: NotificationDelivery): Promise<void>;
  };
  audio: { setMuted(id: string, muted: boolean): Promise<void>; playCue(id: string): Promise<void> };
  events: { subscribe(options?: { signal?: AbortSignal; lastEventId?: string }): AsyncIterable<DockPandaEvent> };
}
