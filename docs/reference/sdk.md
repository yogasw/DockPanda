# SDK

`@dockpanda/sdk` is a typed ESM client for the [Local API](./api). It needs a runtime with Fetch and Web Streams: Node.js, a browser page on a [connected origin](../guide/connect-a-site), or anything that can reach the loopback endpoint.

Keep the bearer token in a trusted local process. Get the token and endpoint from DockPanda's **Local API** settings; rotate the token there to revoke access.

## Install

The package is built in CI from `sdk/` and attached to every [GitHub Release](https://github.com/yogasw/DockPanda/releases) as `dockpanda-sdk-<version>.tgz` (no npm account needed: `npm install https://github.com/yogasw/DockPanda/releases/download/v0.3.0/dockpanda-sdk-0.3.0.tgz`). Or install a downloaded tarball:

```sh
npm install ./dockpanda-sdk-0.1.0.tgz
```

## Use

```js
import { DockPandaClient } from "@dockpanda/sdk";

const client = new DockPandaClient({ token: process.env.DOCKPANDA_TOKEN });
const { features } = await client.capabilities.get();
const { windowId } = await client.open({ url: "https://example.com", profile: "default" });
console.log(windowId);

if (features.events?.available) {
  const controller = new AbortController();
  process.once("SIGINT", () => controller.abort());
  for await (const event of client.events.subscribe({ signal: controller.signal })) {
    console.log(event.type, event.panelId);
  }
}
```

## Constructor

```ts
new DockPandaClient({ baseUrl?: string; token: string; fetch?: typeof fetch })
```

| Option | Default | |
|---|---|---|
| `token` | none | **Required.** Local API bearer token. |
| `baseUrl` | `http://127.0.0.1:19340/v1` | Change when the API port differs. |
| `fetch` | `globalThis.fetch` | Inject a custom or mock `fetch`. |

### `DockPanda.connect(options)` <Badge type="tip" text="new" />

The way in. Returns a ready client without any copied token:

```js
import { DockPanda } from "@dockpanda/sdk";

const dockpanda = await DockPanda.connect({ name: "My dashboard" });
```

It tries, in order:

1. **`window.__DOCKPANDA__`**, when DockPanda opened your page as a [dashboard](../guide/build-a-browser#the-dashboard-bridge). No request, no card.
2. **A saved grant token** under `localStorage` key `dockpanda.grant`. It is checked with `GET /capabilities`; a revoked token (`401`/`403`) is forgotten and the next step runs.
3. **Asking:** `POST /connect`, then polling until the user clicks Allow or Deny in DockPanda. On Allow the token is saved and a client returned.

| Option | Default | |
|---|---|---|
| `name` | none | **Required.** Shown on the Allow / Deny card. 1 to 64 characters. |
| `scopes` | `[]` | Extra permissions to ask for, such as `["apps.launch"]`, listed on the card. A saved key that lacks one is not reused: the user is asked. See [Launch installed apps](../guide/launch-installed-apps). |
| `baseUrl` | `http://127.0.0.1:19340/v1` | Change when the API port differs. |
| `fetch` | `globalThis.fetch` | Inject a custom or mock `fetch`. |
| `storage` | `localStorage` | Anything with `getItem`, `setItem`, `removeItem`. In Node there is no `localStorage`, so pass your own to keep the key between runs; otherwise the script asks every time. |
| `timeoutMs` | `180000` | How long to wait for the user. |
| `pollDelayMs` | `250` | Pause between polls when the server answers `pending`. |
| `signal` | none | An `AbortSignal` that cancels the wait. |
| `scope` | `globalThis` | Where to look for `__DOCKPANDA__` and `localStorage`. For tests. |

It rejects with an error whose `code` is one of:

| `code` | Meaning |
|---|---|
| `denied` | The user clicked Deny, or denied this site in the last 24 hours. Do not retry in a loop. |
| `timeout` | Nobody answered in time, or DockPanda expired the request. |
| `busy` | Another app is waiting for an answer. Try again in a moment. |
| `unavailable` | DockPanda is not running (or not reachable on `baseUrl`). A saved key is kept. |
| `aborted` | Your `signal` was aborted. |

Calling it from a browser tab needs no setup: the browser adds the `Origin` header and DockPanda shows that origin on the card. From a script, the SDK says `kind: "local"` and the card shows *A program on this computer*.

### One file from a CDN

The SDK is a single dependency-free ES module, so a page can import it straight from jsDelivr. Pin a release tag:

```html
<script type="module">
  import { DockPanda } from "https://cdn.jsdelivr.net/gh/yogasw/DockPanda@v0.3.0/sdk/src/index.js";
  const dockpanda = await DockPanda.connect({ name: "My dashboard" });
</script>
```

### `DockPandaClient.fromWindow(scope?, options?)` <Badge type="tip" text="new" />

Builds a client from the bridge DockPanda injects into a dashboard page (`window.__DOCKPANDA__`), so no token is copied or pasted. It throws when the bridge is missing: the page must be opened by a shortcut with `dashboard: true` and its origin must be [connected](../guide/connect-a-site). See [the dashboard bridge](../guide/build-a-browser#the-dashboard-bridge).

```js
const dockpanda = DockPandaClient.fromWindow();
```

## Methods

| Method | HTTP | Returns |
|---|---|---|
| `open({ url, profile? })` | `POST /windows` | `{ windowId, profile }` |
| `listProfiles()` / `profiles.list()` | `GET /profiles` | `Profile[]` |
| `createProfile(name)` / `profiles.create(name)` | `POST /profiles` | `Profile` |
| `capabilities.get()` | `GET /capabilities` | `{ apiVersion: 1, features }` |
| `shortcuts.list()` | `GET /shortcuts` | `Shortcut[]` |
| `shortcuts.create(input)` | `POST /shortcuts` | `Shortcut` |
| `shortcuts.update(id, changes)` (`icon` and `themeColor` accept `null`) | `PATCH /shortcuts/{id}` | `Shortcut` |
| `shortcuts.remove(id)` | `DELETE /shortcuts/{id}` | `void` |
| `shortcuts.open(id, { url?, profile? })` | `POST /shortcuts/{id}/open` | `{ windowId, profile }` (`profile` picks one of the app's profiles) |
| `shortcuts.addProfile(id, { name } \| { profile })` <Badge type="tip" text="new" /> | `POST /shortcuts/{id}/profiles` | `Shortcut` (`profileIds` lists the app's profiles) |
| `shortcuts.removeProfile(id, profileId)` <Badge type="tip" text="new" /> | `DELETE /shortcuts/{id}/profiles/{profileId}` | `Shortcut` |
| `openPanel({ target, profile?, slotId? })` | `POST /panels` | `Panel` |
| `panels.list()` | `GET /panels` | `Panel[]` |
| `panels.open({ url, profile?, x?, y?, width?, height?, visible? })` <Badge type="tip" text="new" /> | `POST /panels` | `Panel` |
| `panels.navigate(id, url)` <Badge type="tip" text="new" /> | `POST /panels/{id}/actions` | `Panel` |
| `panels.back(id)` `forward` `reload` `stop` <Badge type="tip" text="new" /> | `POST /panels/{id}/actions` | `Panel` |
| `panels.getLayout()` / `panels.setLayout(layout)` | `GET` / `PATCH /panels/layout` | `Layout` |
| `panels.focus(id)` `hide` `show` `maximize` `close` | `POST /panels/{id}/actions` | `Panel` |
| `window.setFullscreen(enabled)` | `PUT /window/fullscreen` | `{ enabled }` |
| `theme.get()` <Badge type="tip" text="new" /> | `GET /theme` | `Theme` |
| `theme.set({ mode?, tokens?, css? })` <Badge type="tip" text="new" /> | `PUT /theme` | `Theme` (replaces the whole theme; see [Theme](./theme)) |
| `theme.reset()` <Badge type="tip" text="new" /> | `DELETE /theme` | `Theme` (the default) |
| `manifest.get(id)` <Badge type="tip" text="new" /> | `GET /shortcuts/{id}/manifest` | `Manifest` (see [App manifest](./manifest)) |
| `manifest.set(id, manifest)` <Badge type="tip" text="new" /> | `PUT /shortcuts/{id}/manifest` | `Manifest` (replaces it; rejects with `invalid_manifest` and `error.details`) |
| `manifest.patch(id, partial)` <Badge type="tip" text="new" /> | `PATCH /shortcuts/{id}/manifest` | `Manifest` (JSON merge patch) |
| `manifest.validate(manifest)` <Badge type="tip" text="new" /> | `POST /manifests/validate` | `{ valid, errors, warnings, manifest? }` (dry run) |
| `manifest.schema()` <Badge type="tip" text="new" /> | `GET /manifest/schema` | The manifest JSON Schema with `title`, `description`, `default`, `enum`, `x-group` and `x-widget` on every field |
| `templates.list()` <Badge type="tip" text="new" /> | `GET /templates` | `{ templates }` |
| `shortcuts.createFromTemplate(templateId, overrides?)` <Badge type="tip" text="new" /> | `POST /shortcuts/from-template` | `Shortcut` (`overrides` must supply a `url`) |
| `grants.list()` <Badge type="tip" text="new" /> | `GET /grants` | `{ grants: Grant[] }` (master token only) |
| `grants.revoke(origin)` <Badge type="tip" text="new" /> | `DELETE /grants?origin=` | `void` (master token only) |
| `apps.inspect(url)` <Badge type="tip" text="new" /> | `POST /apps/inspect` | `AppInspection` |
| `installedApps.list()` <Badge type="tip" text="new" /> | `GET /installed-apps` | `{ apps: InstalledApp[] }` (needs the `apps.launch` scope) |
| `installedApps.launch(id)` <Badge type="tip" text="new" /> | `POST /installed-apps/{id}/launch` | `{ launched: true, app }` (needs the `apps.launch` scope) |
| `events.subscribe({ signal?, lastEventId? })` | `GET /events` | `AsyncIterable<DockPandaEvent>` |
| `apps.list()`, `windows.listNative(appId)` | `GET /apps`, `GET /apps/{id}/windows` | Running apps with embeddable windows (Windows); `422` elsewhere |
| `notifications.*`, `audio.*` | per-panel routes | Unsupported today (`422`) |

## Types

```ts
interface OpenWindowRequest { url: string; profile?: string }
interface OpenedWindow { windowId: string; profile: string }
interface Profile { id: string; name: string }
interface ShortcutInput { name: string; url: string; profile?: string; fullscreen?: boolean; iconId?: string; dashboard?: boolean }
interface PanelPlacement { x?: number; y?: number; width?: number; height?: number; visible?: boolean }
interface OpenWebPanelOptions extends PanelPlacement { url: string; profile?: string }
interface Panel { panelId: string; url: string; profileId: string; profile: string; visible: boolean; title: string }
interface DockPandaBridge { readonly endpoint: string; readonly token: string; readonly version: string }
interface Layout {
  revision: number;
  items: Array<{ id: string; x: number; y: number; width: number; height: number; z: number; visible: boolean }>;
}
type PanelTarget =
  | { type: "web"; url: string }
  | { type: "native"; appId: string; nativeWindowId?: string };
interface EventBase<Type extends string, Payload> {
  id: string; type: Type; timestamp: number; // Unix ms
  profileId: string; panelId: string; payload: Payload;
}
type DockPandaEvent =
  | EventBase<"panel.changed", { action: string }>
  | EventBase<"panel.closed", { action: "closed" }>
  | EventBase<"panel.navigated", { url: string }>
  | EventBase<"panel.title", { title: string }>
  | EventBase<"panel.newWindow", { url: string; disposition: "tab" }>
  | { id: string; type: "theme.changed"; timestamp: number; payload: Theme }
  | { id: string; type: "shortcut.manifest.changed"; timestamp: number; payload: { shortcutId: string; manifest: Manifest } };
type ThemeMode = "light" | "dark" | "system";
interface Theme { mode: ThemeMode; tokens: Record<string, string>; css?: string }
// Manifest, ManifestInput, ManifestPatch, ManifestValidation and ManifestTemplate: see the field list in ./manifest
// and sdk/src/index.d.ts. `shortcuts.create({ manifest })` also works.
interface Capability { available: boolean; reason?: string }
type NotificationPermission = "granted" | "denied" | "prompt";
type NotificationDelivery = "os" | "dashboard" | "silent";
```

Shortcuts use camelCase fields (`profileId`, `iconId`) in the HTTP API and in the TypeScript typings.

## Errors

A non-2xx response throws an error that exposes the API `code` and the HTTP `status`:

```js
try {
  await client.open({ url: "https://example.com", profile: "missing" });
} catch (err) {
  console.error(err.status, err.code); // 404 "profile_not_found"
}
```

See the [error table](./api#errors) for every code.

## Good practice

- Check [capabilities](./capabilities) before calling backend-dependent operations. Native targets, overlapping layout, notifications and audio may return `unsupported_capability`.
- For reconnects, fetch a fresh `panels.list()` and pass the last processed event ID as `lastEventId`. Replay is bounded to recent events.
- Event timestamps are Unix milliseconds.
