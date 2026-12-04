# Local API

DockPanda serves an HTTP API on the loopback interface only.

- **Base URL:** `http://127.0.0.1:19340/v1`
- **Auth:** `Authorization: Bearer <local-token>` on every request. Copy the token from **Settings → Local API**; rotating it there revokes all clients.
- **Format:** JSON bodies, `Content-Type: application/json`.
- **Contract:** [`contracts/openapi.yaml`](https://github.com/yogasw/DockPanda/blob/develop/contracts/openapi.yaml) (OpenAPI 3.1, API version `1`).
- **Browsers:** only [paired origins](../guide/pair-a-website) may call from a web page.

Health probe, no token needed: `GET /health` → `204 No Content`.

```sh
export DOCKPANDA_TOKEN="…"   # from Local API settings
alias dp='curl -sS -H "Authorization: Bearer $DOCKPANDA_TOKEN" -H "Content-Type: application/json"'
```

## Errors

Every error uses the same envelope:

```json
{ "error": { "code": "profile_not_found", "message": "The requested profile does not exist" } }
```

| HTTP | `code` | Meaning |
|---|---|---|
| 400 | `invalid_request` | Body is missing, not JSON, or has the wrong shape. |
| 400 | `invalid_url` | URL is not an absolute `http://` or `https://` URL. |
| 400 | `invalid_profile` | Profile name is empty, too long, or a duplicate. |
| 400 | `invalid_shortcut` | Shortcut name or `iconId` is invalid. |
| 400 | `invalid_origin` | An origin is not a clean HTTP(S) origin. |
| 400 | `invalid_layout`, `layout_invalid` | Layout geometry or item list is invalid. |
| 401 | `unauthorized` | Token missing, wrong or rotated. |
| 403 | `loopback_only` | The request did not come from a loopback address. |
| 403 | `origin_not_allowed` | A browser page called from an origin that is not paired. |
| 404 | `profile_not_found` | No profile with that name. |
| 404 | `shortcut_not_found` | No shortcut with that ID. |
| 404 | `panel_not_found` | No panel with that ID in this session. |
| 409 | `revision_conflict` | The layout `revision` is stale. Re-read and retry. |
| 422 | `unsupported_capability` | This backend or target does not implement the operation. See [Capabilities](./capabilities). |
| 422 | `layout_overlap_unsupported` | Visible layout rectangles overlap. |
| 500 | `window_open_failed`, `panel_open_failed`, `panel_action_failed`, `panel_list_failed`, `layout_apply_failed`, `layout_read_failed`, `fullscreen_failed` | The host could not complete the native operation. |
| 500 | `state_error` | Local state could not be read or written. |

## Windows

### `POST /v1/windows`

Open an HTTP(S) URL as a panel in the main launcher window. Every successful request creates one web panel.

```sh
dp -X POST http://127.0.0.1:19340/v1/windows \
  -d '{"url":"https://example.com","profile":"work"}'
```

| Field | Type | |
|---|---|---|
| `url` | string | **Required.** Absolute `http://` or `https://` URL. |
| `profile` | string | Profile display name. Defaults to `default`. |

`201 Created` once the panel exists and navigation has started. The page may still show a network error afterwards.

```json
{ "windowId": "win-42", "profile": "work" }
```

Errors: `400 invalid_request`, `400 invalid_url`, `401`, `404 profile_not_found`, `500 window_open_failed`.

## Profiles

### `GET /v1/profiles`

```sh
dp http://127.0.0.1:19340/v1/profiles
```

```json
[{ "id": "7d3c4f0e-5d57-4c7a-9a0e-6a5d3c2b1f10", "name": "default" }]
```

### `POST /v1/profiles`

```sh
dp -X POST http://127.0.0.1:19340/v1/profiles -d '{"name":"work"}'
```

`name` is required, 1–64 characters, unique. Returns `201` with the created profile. Errors: `400 invalid_profile`.

## Shortcuts

A shortcut object:

```json
{
  "id": "2f6c5e1a-0b4d-4f4b-8d0e-3a8f6a2b9c11",
  "name": "Office",
  "url": "https://office.example.com/",
  "profileId": "7d3c4f0e-5d57-4c7a-9a0e-6a5d3c2b1f10",
  "fullscreen": true,
  "iconId": null
}
```

### `GET /v1/shortcuts`

Lists persisted shortcuts.

### `POST /v1/shortcuts`

```sh
dp -X POST http://127.0.0.1:19340/v1/shortcuts \
  -d '{"name":"Office","url":"https://office.example.com","profile":"work","fullscreen":true}'
```

| Field | Type | |
|---|---|---|
| `name` | string | **Required.** Up to 128 characters, no control characters. |
| `url` | string | **Required.** HTTP(S) URL. |
| `profile` | string | Profile display name. Defaults to `default`. |
| `fullscreen` | boolean | Default `false`. |
| `iconId` | string | Optional, up to 256 characters. |

Returns `201` with the shortcut. Errors: `400 invalid_request | invalid_url | invalid_shortcut`, `404 profile_not_found`.

### `PATCH /v1/shortcuts/{id}`

Send only the fields to change: `name`, `url`, `profile`, `fullscreen`, `iconId`. Set `"iconId": null` to clear the icon. Returns `200` with the updated shortcut. Errors: `400`, `404 shortcut_not_found`, `404 profile_not_found`.

### `DELETE /v1/shortcuts/{id}`

`204 No Content`. Errors: `404 shortcut_not_found`.

### `POST /v1/shortcuts/{id}/open`

Open the shortcut, or focus its panel if it is already open. An optional body `{ "url": "https://…" }` overrides the target for this call only.

```json
{ "windowId": "win-43", "profile": "work" }
```

Errors: `404 shortcut_not_found`, `400 invalid_url`, `500 window_open_failed`.

## Panels

A panel descriptor:

```json
{
  "panelId": "win-42",
  "url": "https://example.com/",
  "profileId": "7d3c4f0e-5d57-4c7a-9a0e-6a5d3c2b1f10",
  "profile": "work",
  "visible": true
}
```

Panel IDs are valid for the current session only. All panel endpoints return `422 unsupported_capability` when the backend does not manage panels.

### `GET /v1/panels`

Returns an array of panel descriptors.

### `POST /v1/panels`

```sh
dp -X POST http://127.0.0.1:19340/v1/panels \
  -d '{"target":{"type":"web","url":"https://example.com"},"profile":"work","slotId":"main"}'
```

| Field | Type | |
|---|---|---|
| `target` | object | **Required.** `{ "type": "web", "url": "…" }`. `{ "type": "native", … }` is defined but unsupported today. |
| `profile` | string | Profile name. Defaults to `default`. |
| `slotId` | string | Optional slot hint for dashboards. |

Returns `201` with the panel descriptor.

### `GET /v1/panels/layout`

```json
{
  "revision": 3,
  "items": [
    { "id": "win-42", "x": 0, "y": 0, "width": 640, "height": 720, "z": 1, "visible": true }
  ]
}
```

### `PATCH /v1/panels/layout`

Apply a full layout atomically. Coordinates are logical pixels relative to the workspace content area. Visible rectangles must not overlap. Send the `revision` you last read.

| Status | Code | When |
|---|---|---|
| `200` | | Applied. Body is the new committed layout. |
| `400` | `invalid_layout` / `layout_invalid` | Bad geometry (negative, non-finite, zero size, out of range), duplicate or empty IDs, more than 128 items. |
| `404` | `panel_not_found` | A panel in the layout no longer exists. |
| `409` | `revision_conflict` | Stale `revision`. |
| `422` | `layout_overlap_unsupported` | Two visible items overlap. |

### `POST /v1/panels/{id}/actions`

```sh
dp -X POST http://127.0.0.1:19340/v1/panels/win-42/actions -d '{"action":"maximize"}'
```

`action` is one of `focus`, `hide`, `show`, `maximize`, `close`. Returns `200` with the descriptor after the action. Errors: `400 invalid_request`, `404 panel_not_found`, `500 panel_action_failed`.

## Window

### `PUT /v1/window/fullscreen`

```sh
dp -X PUT http://127.0.0.1:19340/v1/window/fullscreen -d '{"enabled":true}'
```

```json
{ "enabled": true }
```

The response is the **actual** state after the change. Errors: `400 invalid_request`, `422 unsupported_capability`, `500 fullscreen_failed`.

## Origins <Badge type="tip" text="new" />

### `GET /v1/origins`

```json
{ "origins": ["https://wick.example.com"] }
```

### `PUT /v1/origins`

Replace the list of paired origins (same body and response). At most 32 origins are stored. Errors: `400 invalid_request`, `400 invalid_origin`, `401`. See [Pair a website](../guide/pair-a-website).

## Events

### `GET /v1/events`

Server-Sent Events stream of panel lifecycle events. See [Events](./events).

## Capabilities

### `GET /v1/capabilities`

```json
{
  "apiVersion": 1,
  "features": {
    "profiles": { "available": true },
    "panels": { "available": true },
    "notifications": { "available": false, "reason": "This backend capability is not implemented yet" }
  }
}
```

See [Capabilities](./capabilities).

## Not yet implemented

These routes exist so clients get a clear answer: they return `422 unsupported_capability` on current backends.

| Route | Purpose |
|---|---|
| `GET /v1/apps`, `GET /v1/apps/{id}/windows` | Native application catalog and windows. |
| `GET`/`POST /v1/panels/{id}/notification-permission` | Notification permission per panel. |
| `PUT /v1/panels/{id}/notification-policy` | Delivery policy (`os`, `dashboard`, `silent`). |
| `PUT /v1/panels/{id}/audio` | Mute a panel. |
| `POST /v1/audio/cues/{id}/play` | Play a registered cue. |
