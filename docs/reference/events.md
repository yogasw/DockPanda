# Events (SSE)

`GET /v1/events` opens a [Server-Sent Events](https://developer.mozilla.org/docs/Web/API/Server-sent_events) stream of panel lifecycle and browsing events. It needs the bearer token like every other endpoint, so use `fetch` (or the [SDK](./sdk)) rather than `EventSource`, which cannot set headers.

```sh
curl -N -H "Authorization: Bearer $DOCKPANDA_TOKEN" http://127.0.0.1:19340/v1/events
```

## Event envelope

Each event has an SSE `id` (a UUID), an SSE `event` name equal to its `type`, and a JSON `data` field:

```text
id: 6f1b0b0e-3a77-4b0d-8c1d-5d0c1f9f2a10
event: panel.changed
data: {"id":"6f1b0b0e-3a77-4b0d-8c1d-5d0c1f9f2a10","type":"panel.changed","timestamp":1796380800000,"profileId":"7d3c4f0e-5d57-4c7a-9a0e-6a5d3c2b1f10","panelId":"win-42","payload":{"action":"opened"}}
```

| Field | Type | |
|---|---|---|
| `id` | UUID | Unique event ID. Use it to resume. |
| `type` | string | `panel.changed`, `panel.closed`, `panel.navigated`, `panel.title` or `panel.newWindow`. |
| `timestamp` | number | Unix time in **milliseconds**. |
| `profileId` | UUID | Profile that owns the panel. |
| `panelId` | string | Panel the event refers to. |
| `payload` | object | Event details; the shape depends on `type` (see below). |

## Event types

| `type` | `payload.action` | Emitted when |
|---|---|---|
| `panel.changed` | `opened` | A panel was created. |
| `panel.changed` | `focused` | A panel was brought to the front. |
| `panel.changed` | `hidden` | A panel was hidden. |
| `panel.changed` | `shown` | A hidden panel was shown. |
| `panel.changed` | `maximized` | A panel was maximized. |
| `panel.closed` | `closed` | A panel was closed. |
| `panel.changed` | `back`, `forward`, `reloaded`, `stopped`, `navigating` | A navigation action was requested through the API. |
| `panel.navigated` | | A panel committed a navigation. `payload`: `{ "url": "https://…" }`. Redirects emit one event per hop; `history.pushState` changes inside a page do not emit one. |
| `panel.title` | | A panel's document title changed. `payload`: `{ "title": "…" }`. Not repeated for an identical title. |
| `panel.newWindow` | | A page called `window.open` or followed a `target="_blank"` link. `payload`: `{ "url": "https://…", "disposition": "tab" }`. |

`panel.navigated`, `panel.title` and `panel.newWindow` carry the data in `payload` and the panel in the envelope's `panelId`. The current URL and title are also on the [panel descriptor](./api#panels).

### New windows stay inside DockPanda

DockPanda never opens the operating system's browser for a page. When a page asks for a new window:

- **A client is listening on `/v1/events`:** DockPanda denies the native popup and emits `panel.newWindow`. Your client decides what to do, usually by opening a tab with `panels.open`.
- **Nobody is listening:** DockPanda opens the URL as a new panel in the same profile.

Only `http` and `https` URLs are honored; any other scheme is dropped. See [Build your own in-app browser](../guide/build-a-browser).

Notification, badge and audio events are planned; see [Capabilities](./capabilities).

## Reconnect and replay

The server keeps the **last 128 events** in memory. To resume, reconnect with the ID of the last event you processed in the `Last-Event-ID` header. You receive everything after it, then live events. If the ID is no longer retained, nothing is replayed, so fetch a fresh `GET /v1/panels` list first and then subscribe.

```sh
curl -N -H "Authorization: Bearer $DOCKPANDA_TOKEN" \
  -H "Last-Event-ID: 6f1b0b0e-3a77-4b0d-8c1d-5d0c1f9f2a10" \
  http://127.0.0.1:19340/v1/events
```

The stream ends when the token is rotated. Reconnect with the new token.

## With the SDK

```js
const controller = new AbortController();
for await (const event of client.events.subscribe({ signal: controller.signal })) {
  console.log(event.type, event.panelId, event.payload);
}
```

Pass `lastEventId` to `subscribe()` to resume.
