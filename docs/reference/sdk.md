# SDK

`@dockpanda/sdk` is a typed ESM client for the [Local API](./api). It needs a runtime with Fetch and Web Streams: Node.js, a browser page on a [paired origin](../guide/pair-a-website), or anything that can reach the loopback endpoint.

Keep the bearer token in a trusted local process. Get the token and endpoint from DockPanda's **Local API** settings; rotate the token there to revoke access.

## Install

The package is built in CI from `sdk/`. Install the packed tarball:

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

## Methods

| Method | HTTP | Returns |
|---|---|---|
| `open({ url, profile? })` | `POST /windows` | `{ windowId, profile }` |
| `listProfiles()` / `profiles.list()` | `GET /profiles` | `Profile[]` |
| `createProfile(name)` / `profiles.create(name)` | `POST /profiles` | `Profile` |
| `capabilities.get()` | `GET /capabilities` | `{ apiVersion: 1, features }` |
| `shortcuts.list()` | `GET /shortcuts` | `Shortcut[]` |
| `shortcuts.create(input)` | `POST /shortcuts` | `Shortcut` |
| `shortcuts.update(id, changes)` | `PATCH /shortcuts/{id}` | `Shortcut` |
| `shortcuts.remove(id)` | `DELETE /shortcuts/{id}` | `void` |
| `shortcuts.open(id, { url? })` | `POST /shortcuts/{id}/open` | `{ windowId, profile }` |
| `openPanel({ target, profile?, slotId? })` | `POST /panels` | `Panel` |
| `panels.list()` | `GET /panels` | `Panel[]` |
| `panels.getLayout()` / `panels.setLayout(layout)` | `GET` / `PATCH /panels/layout` | `Layout` |
| `panels.focus(id)` `hide` `show` `maximize` `close` | `POST /panels/{id}/actions` | `Panel` |
| `window.setFullscreen(enabled)` | `PUT /window/fullscreen` | `{ enabled }` |
| `origins.list()` <Badge type="tip" text="new" /> | `GET /origins` | `{ origins: string[] }` |
| `origins.set(origins)` <Badge type="tip" text="new" /> | `PUT /origins` | `{ origins: string[] }` |
| `events.subscribe({ signal?, lastEventId? })` | `GET /events` | `AsyncIterable<DockPandaEvent>` |
| `apps.list()`, `windows.listNative(appId)` | `GET /apps`, `GET /apps/{id}/windows` | Unsupported today (`422`) |
| `notifications.*`, `audio.*` | per-panel routes | Unsupported today (`422`) |

## Types

```ts
interface OpenWindowRequest { url: string; profile?: string }
interface OpenedWindow { windowId: string; profile: string }
interface Profile { id: string; name: string }
interface ShortcutInput { name: string; url: string; profile?: string; fullscreen?: boolean; iconId?: string }
interface Panel { panelId: string; url: string; profileId: string; profile: string; visible: boolean }
interface Layout {
  revision: number;
  items: Array<{ id: string; x: number; y: number; width: number; height: number; z: number; visible: boolean }>;
}
type PanelTarget =
  | { type: "web"; url: string }
  | { type: "native"; appId: string; nativeWindowId?: string };
interface DockPandaEvent {
  id: string; type: string; timestamp: number; // Unix ms
  profileId: string; panelId?: string; payload: unknown;
}
interface Capability { available: boolean; reason?: string }
type NotificationPermission = "granted" | "denied" | "prompt";
type NotificationDelivery = "os" | "dashboard" | "silent";
```

::: warning Shortcut field names
The HTTP API returns shortcuts with camelCase fields (`profileId`, `iconId`). The `Shortcut` TypeScript interface currently declares `profile_id` and `icon_id`. Read the camelCase names at runtime until the typings are aligned.
:::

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
