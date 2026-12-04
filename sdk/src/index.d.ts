export interface OpenWindowRequest { url: string; profile?: string }
export interface OpenedWindow { windowId: string; profile: string }
export interface Profile { id: string; name: string; data_dir: string }
export interface ApiError { error: { code: string; message: string } }

/** Authenticated client for DockPanda's local loopback API. Keep the token in trusted local code. */
export declare class DockPandaClient {
  constructor(options: { baseUrl?: string; token: string; fetch?: typeof fetch });
  open(request: OpenWindowRequest): Promise<OpenedWindow>;
  listProfiles(): Promise<Profile[]>;
  createProfile(name: string): Promise<Profile>;
}
