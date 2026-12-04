export interface OpenWindowRequest { url: string; profile?: string }
export interface OpenedWindow { windowId: string; profile: string }
export interface Profile { id: string; name: string }
export interface ApiError { error: { code: string; message: string } }
export interface Capability { available: boolean; reason?: string }
export interface ShortcutInput { name: string; url: string; profile?: string; fullscreen?: boolean; iconId?: string }
export interface Shortcut { id: string; name: string; url: string; profile_id: string; fullscreen: boolean; icon_id: string | null }
export type PanelTarget =
  | { type: "web"; url: string }
  | { type: "native"; appId: string; nativeWindowId?: string };
export interface OpenPanelRequest { target: PanelTarget; profile?: string; slotId?: string }
export interface Panel { panelId: string; url: string; profileId: string; profile: string; visible: boolean }
export interface Layout {
  revision: number;
  items: Array<{ id: string; x: number; y: number; width: number; height: number; z: number; visible: boolean }>;
}
export interface NativeWindow { id: string; title: string; actions: string[] }
export interface NativeApp { id: string; name: string; iconId: string }
export type NotificationPermission = "granted" | "denied" | "prompt";
export type NotificationDelivery = "os" | "dashboard" | "silent";
export interface DockPandaEvent {
  id: string;
  type: string;
  timestamp: number;
  profileId: string;
  panelId?: string;
  payload: unknown;
}

/** Authenticated client for DockPanda's local loopback API. */
export declare class DockPandaClient {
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
