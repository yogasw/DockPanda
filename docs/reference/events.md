# Events (SSE)

Pages inside DockPanda receive panel lifecycle and browsing events through the SDK. The bridge has no stream, so `events.subscribe()` long-polls `events.poll` and resumes from the last event it delivered.

```js
const controller = new AbortController();
for await (const event of dockpanda.events.subscribe({ signal: controller.signal })) {
  console.log(event.type, event.panelId);
}
```

## Event envelope

Each event has an `id` (a UUID), a `type`, and a JSON payload:

```text
id: 6f1b0b0e-3a77-4b0d-8c1d-5d0c1f9f2a10
event: panel.changed
data: {"id":"6f1b0b0e-3a77-4b0d-8c1d-5d0c1f9f2a10","type":"panel.changed","timestamp":1796380800000,"profileId":"7d3c4f0e-5d57-4c7a-9a0e-6a5d3c2b1f10","panelId":"win-42","payload":{"action":"opened"}}
```

| Field | Type | |
|---|---|---|
| `id` | UUID | Unique event ID. Use it to resume. |
| `type` | string | `panel.changed`, `panel.closed`, `panel.navigated`, `panel.title`, `panel.newWindow`, `panel.badge`, `panel.notification`, `chrome.button`, `panel.moved`, `panel.resized`, `panels.gesture`, `window.fullscreen`, `theme.changed`, `shortcut.manifest.changed` or `capabilities.changed`. |
| `timestamp` | number | Unix time in **milliseconds**. |
| `profileId` | UUID | Profile that owns the panel. Absent on `panels.gesture`, `window.fullscreen`, `theme.changed`, `shortcut.manifest.changed` and `capabilities.changed`. |
| `panelId` | string | Panel the event refers to. Absent on `panels.gesture`, `window.fullscreen`, `theme.changed`, `shortcut.manifest.changed` and `capabilities.changed`. |
| `payload` | object | Event details; the shape depends on `type` (see below). |

## Event types

| `type` | `payload.action` | Emitted when |
|---|---|---|
| `panel.changed` | `opened` | A panel was created. |
| `panel.changed` | `focused` | A panel was brought to the front. |
| `panel.changed` | `hidden` | A panel was hidden. |
| `panel.changed` | `shown` | A hidden panel was shown. |
| `panel.changed` | `maximized` | A panel was maximized. |
| `panel.changed` | `frozen` | A panel was frozen. |
| `panel.changed` | `unfrozen` | A frozen panel was shown again. Also sent when the user freezes or unfreezes a panel from its header's menu. |
| `panel.closed` | `closed` | A panel was closed. |
| `panel.changed` | `back`, `forward`, `reloaded`, `stopped`, `navigating` | A navigation action was requested through the API. |
| `panel.navigated` | | A panel committed a navigation. `payload`: `{ "url": "https://…" }`. Redirects emit one event per hop; `history.pushState` changes inside a page do not emit one. |
| `panel.title` | | A panel's document title changed. `payload`: `{ "title": "…" }`. Not repeated for an identical title. |
| `panel.newWindow` | | A page called `window.open` or followed a `target="_blank"` link. `payload`: `{ "url": "https://…", "disposition": "tab" }`. |
| `panel.badge` | | A panel's unread count changed. `payload`: `{ "count": 3 }`. See [Badges](#badges). |
| `panel.notification` | | A page created a web `Notification`. `payload`: `{ "title": "…", "body": "…" }`. See [Notifications](#notifications). |
| `chrome.button` | | A button of a panel's [header](../guide/panels#panel-header-chrome) was clicked. `payload`: `{ "id": "<panel id>", "button": "<button id>" }`. |
| `panel.moved` | | The user moved a panel by its header. `payload`: `{ "x": 40, "y": 24, "width": 640, "height": 480 }`, logical pixels inside the launcher window. Sent about ten times a second during the drag and once more when it ends. |
| `panel.resized` | | The user resized a panel by the grip of its header. Same `payload` and rate as `panel.moved`. |
| `panels.gesture` | | A [canvas gesture](../guide/panels#canvas-gestures) began or ended. It belongs to no panel. `payload`: `{ "active": true, "reason": "begin" }`; `reason` is `begin`, `end`, or `timeout` when the host ended a gesture nobody updated for 2 seconds. |
| `window.fullscreen` | | The launcher window entered or left fullscreen. `payload`: `{ "enabled": true }`, the actual state after the OS transition. |
| `theme.changed` | | The shell theme was set or reset, by an app or from the shell's menu. `payload`: the stored theme, `{ "mode": "dark", "tokens": { … }, "css": "…" }` (`css` only when set). After a reset it is the default, `{ "mode": "system", "tokens": {} }`. See [Theme](./theme). |
| `shortcut.manifest.changed` | | A shortcut's [manifest](./manifest) was created, replaced or patched, through the API or the shell's manifest editor. `payload`: `{ "shortcutId": "…", "manifest": { … } }` with the stored manifest. |
| `capabilities.changed` | | The set of available [capabilities](./capabilities) changed. `payload`: `{ "reason": "…" }`. Read `GET /v1/capabilities` again. |

`panel.navigated`, `panel.title` and `panel.newWindow` carry the data in `payload` and the panel in the envelope's `panelId`. The current URL and title are also on the [panel descriptor](./api#panels).

### New windows stay inside DockPanda

DockPanda never opens the operating system's browser for a page. When a page asks for a new window:

- **A client is listening on `/v1/events`:** DockPanda denies the native popup and emits `panel.newWindow`. Your client decides what to do, usually by opening a tab with `panels.open`.
- **Nobody is listening:** DockPanda opens the URL as a new panel in the same profile.

Only `http` and `https` URLs are honored; any other scheme is dropped. See [Build your own in-app browser](../guide/build-a-browser).

### Badges

`panel.badge` is derived from the page title that `panel.title` already reports: a title that starts with `(N) ` or `[N] ` (for example `(3) Inbox`) means N unread items. The event is sent only when the count changes, and `count` is `0` once the prefix disappears. A panel that never had a prefix emits nothing, and closing a panel forgets its count.

### Notifications

Every panel wraps `window.Notification` so that creating a notification is also reported as `panel.notification`. The page still gets its own `Notification` object and behaves as it did before. Only `title` and `body` are reported (truncated to 200 and 600 characters), and a page is limited to 20 reports a minute. The event is a report from an untrusted page, not a confirmed OS banner: treat the text as untrusted input. Notifications raised through a service worker are not reported yet.

Audio events are planned; see [Capabilities](./capabilities).

## Reconnect and replay

The server keeps the **last 128 events** in memory. To resume, pass the ID of the last event you processed as `lastEventId`. You receive everything after it, then live events. If the ID is no longer retained, nothing is replayed, so call `panels.list()` first and then subscribe.

```js
dockpanda.events.subscribe({ lastEventId: "6f1b0b0e-3a77-4b0d-8c1d-5d0c1f9f2a10" });
```

## With the SDK

```js
const controller = new AbortController();
for await (const event of client.events.subscribe({ signal: controller.signal })) {
  console.log(event.type, event.panelId, event.payload);
}
```

Pass `lastEventId` to `subscribe()` to resume.
