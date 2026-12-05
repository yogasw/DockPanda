# Local API

DockPanda serves an HTTP API on the loopback interface only.

- **Base URL:** `http://127.0.0.1:19340/v1`
- **Auth:** `Authorization: Bearer <token>` on every request except `/health` and [`/connect`](#connect). Apps get their own token by [asking the user](../guide/connect-a-site); scripts on the same machine can use the master token under **Connected apps → Advanced (for developers)**, where replacing it revokes it.
- **Format:** JSON bodies, `Content-Type: application/json`.
- **Contract:** [`contracts/openapi.yaml`](https://github.com/yogasw/DockPanda/blob/develop/contracts/openapi.yaml) (OpenAPI 3.1, API version `1`).
- **Browsers:** only [connected origins](../guide/connect-a-site) may call from a web page; any page may ask to connect.

Health probe, no token needed: `GET /health` → `204 No Content`.

```sh
export DOCKPANDA_TOKEN="…"   # master token, or a grant token from /v1/connect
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
| 400 | `invalid_shortcut` | Shortcut name, `iconId`, `icon` or `themeColor` is invalid, or `isolated` was combined with `profile`. |
| 502 | `fetch_failed` | [`POST /v1/apps/inspect`](#post-v1-apps-inspect) could not load the page. The message says why. |
| 400 | `invalid_origin` | The `Origin` header is not a clean HTTP(S) origin. |
| 400 | `origin_required`, `invalid_name`, `invalid_scopes` | [`POST /v1/connect`](#post-v1-connect) has no origin or local name, the name is invalid, or `scopes` lists something unknown. |
| 400 | `invalid_app_id` | The id given to [`POST /v1/installed-apps/{id}/launch`](#post-v1-installed-apps-id-launch) is not shaped like an id from the list. |
| 403 | `scope_required` | The app's grant was not allowed the permission this call needs (for example `apps.launch`). Connect again asking for it. |
| 404 | `app_not_found` | The app id is not in the installed-apps catalog. List again: the app may have been uninstalled. |
| 400 | `invalid_layout`, `layout_invalid` | Layout geometry or item list is invalid. |
| 400 | `invalid_geometry` | `x`, `y`, `width`, `height` on `POST /v1/panels` are partial or out of range. |
| 401 | `unauthorized` | Token missing, wrong, replaced or revoked, or a grant token used from another origin. |
| 403 | `loopback_only` | The request did not come from a loopback address. |
| 403 | `origin_not_allowed` | A browser page called from an origin the user has not connected. |
| 404 | `request_not_found`, `grant_not_found` | Unknown or expired connect request; no grant for that origin. |
| 429 | `request_pending`, `recently_denied` | Another connect request is waiting; this origin was denied in the last 24 hours. |
| 404 | `profile_not_found` | No profile with that name. |
| 404 | `shortcut_not_found` | No shortcut with that ID. |
| 404 | `panel_not_found` | No panel with that ID in this session. |
| 409 | `revision_conflict` | The layout `revision` is stale. Re-read and retry. |
| 422 | `unsupported_capability` | This backend or target does not implement the operation. See [Capabilities](./capabilities). |
| 422 | `layout_overlap_unsupported` | Visible layout rectangles overlap **and share the same `z`**. |
| 500 | `app_list_failed`, `app_launch_failed` | The installed apps could not be scanned, or the OS refused to start the program. |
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
  "profileIds": ["7d3c4f0e-5d57-4c7a-9a0e-6a5d3c2b1f10", "0b6c2f3a-1d8e-4f57-9c1a-52d3e8a7b911"],
  "fullscreen": true,
  "iconId": null,
  "dashboard": false,
  "icon": null,
  "themeColor": null,
  "standalone": false,
  "showAddressBar": false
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
| `icon` | string | Site icon as a base64 `data:` URL: `png`, `svg`, `webp` or `ico`, at most 256 KB in total. Use [`/v1/apps/inspect`](#post-v1-apps-inspect) to get one. |
| `themeColor` | string | `#rgb` or `#rrggbb`. |
| `standalone` | boolean | Default `false`. Marks an installed app. A custom shell decides its own chrome. |
| `showAddressBar` | boolean | Default `false`. The built-in launcher shows the address bar for this app. Without it an app opens with its name, icon and profile in the header. |
| `isolated` | boolean | Default `false`. Creates a profile named `app-<name>` (`app-<name>-2`, `-3` when taken) and uses it, so the app has its own cookies and sign-ins. Cannot be combined with `profile`. |
| `dashboard` | boolean | Default `false`. When `true` and the page's origin is [connected](../guide/connect-a-site), the page gets the [dashboard bridge](../guide/build-a-browser#the-dashboard-bridge) (`window.__DOCKPANDA__`). |

Returns `201` with the shortcut. Errors: `400 invalid_request | invalid_url | invalid_shortcut`, `404 profile_not_found`.

### `PATCH /v1/shortcuts/{id}`

Send only the fields to change: `name`, `url`, `profile`, `fullscreen`, `iconId`, `dashboard`, `icon`, `themeColor`, `standalone`, `showAddressBar`, `isolated`. Set `"iconId": null`, `"icon": null` or `"themeColor": null` to clear a field. `"isolated": true` moves the shortcut to a new profile of its own, and `"profile": "<name>"` moves it to an existing profile (open the shortcut again to apply it to its panel). Returns `200` with the updated shortcut. Errors: `400`, `404 shortcut_not_found`, `404 profile_not_found`.

### `DELETE /v1/shortcuts/{id}`

`204 No Content`. Errors: `404 shortcut_not_found`.

### `POST /v1/shortcuts/{id}/open`

Open the shortcut, or focus its panel if it is already open. An optional body overrides the target for this call only: `{ "url": "https://…" }`, and `{ "profile": "work" }` to open it with one of the app's [own profiles](#app-profiles) (the default profile when left out). An app open in one profile and the same app in another are separate windows: opening one never replaces or moves the other, and the app's default profile never changes.

```json
{ "windowId": "win-43", "profile": "work" }
```

Errors: `404 shortcut_not_found`, `404 profile_not_found`, `400 profile_not_in_app` (a profile the app does not hold), `400 invalid_url`, `500 window_open_failed`.

### App profiles

Like a browser, each app holds its own list of profiles. `profileId` is the **default** (what opens when none is chosen) and `profileIds` lists every profile the app holds, the default included. Saved apps from before this existed hold just their default; they are migrated when the state is read. A profile keeps its own cookies and sign-ins; removing it from an app keeps its data.

#### `POST /v1/shortcuts/{id}/profiles`

Gives the app another profile: `{ "name": "work" }` creates a new one (named `work`, or `<app>-work` when another app already uses that name), `{ "profile": "personal" }` attaches one that exists. Send exactly one. Answers `201` with the updated shortcut.

```sh
curl -X POST http://127.0.0.1:19340/v1/shortcuts/$ID/profiles \
  -H "Authorization: Bearer $DOCKPANDA_TOKEN" -H "Content-Type: application/json" \
  -d '{"name":"work"}'
```

Errors: `400 invalid_request`, `400 invalid_profile` (empty or duplicate name), `404 shortcut_not_found`, `404 profile_not_found`.

#### `DELETE /v1/shortcuts/{id}/profiles/{profileId}`

Takes a profile off the app and answers the updated shortcut. Removing the default makes the next profile the default. Errors: `404 shortcut_not_found`, `404 profile_not_in_app`, `409 last_app_profile` (an app keeps at least one).

Make another profile the default with `PATCH /v1/shortcuts/{id}` and `{ "profile": "work" }`; it is added to the list when the app did not hold it.

## Apps

### `POST /v1/apps/inspect`

Reads a site so a client can offer to install it as an app. DockPanda fetches the page itself, so the answer does not depend on CORS.

```sh
dp -X POST http://127.0.0.1:19340/v1/apps/inspect -d '{"url":"https://mail.example.com"}'
```

```json
{
  "url": "https://mail.example.com/",
  "name": "Acme Mail",
  "shortName": "Mail",
  "startUrl": "https://mail.example.com/inbox",
  "scope": "https://mail.example.com/",
  "display": "standalone",
  "themeColor": "#1a73e8",
  "backgroundColor": "#ffffff",
  "icon": "data:image/png;base64,iVBORw0KGgo…",
  "hasManifest": true
}
```

| Field | |
|---|---|
| `url` | The page address after redirects. |
| `name` | Manifest `name`, else `short_name`, else the page `<title>`, else the host. |
| `startUrl` | Manifest `start_url` resolved against the manifest address. The page address when there is no manifest. |
| `display` | Manifest `display`, lower-cased, or `null`. Use `standalone`, `minimal-ui` and `fullscreen` as the hint to open without an address bar. |
| `themeColor`, `backgroundColor` | `#rgb` or `#rrggbb`, or `null`. Color names and `rgb()` values are dropped. |
| `icon` | The best icon as a `data:` URL, or `null`. |
| `hasManifest` | `false` when the page has no usable manifest. `name` is then the page title and `icon` the favicon. |

How it looks: the page is fetched over `http` or `https` only, with a 5 second timeout, at most 5 redirects and 2 MB of HTML. The manifest is linked with `<link rel="manifest">` and limited to 512 KB. The icon is the best manifest icon (purpose `any`, `png`, the largest one of at least 96 px), then `apple-touch-icon`, then `/favicon.ico`. Each icon is limited to 256 KB, its type is checked from the bytes, and anything that is not a `png`, `svg`, `webp` or `ico` image is skipped.

Errors: `400 invalid_url`, `400 invalid_request`, `401 unauthorized`, `502 fetch_failed`. Needs the bearer token like every other call.

## Installed apps

The OS applications on this computer that a connected app may start: Windows Start Menu shortcuts and registered App Paths, macOS apps in `/Applications` and `~/Applications`, Linux `.desktop` files. Both calls need the **`apps.launch`** [scope](#scopes) (the master token from a local script always has it) and answer `422 unsupported_capability` where there is no scanner (check the `installedApps` [capability](./capabilities)). Not to be confused with `GET /v1/apps`, which lists *running* apps whose windows can be embedded in a panel (Windows).

### `GET /v1/installed-apps`

```sh
curl -H "Authorization: Bearer $DOCKPANDA_TOKEN" http://127.0.0.1:19340/v1/installed-apps
```

```json
{
  "apps": [
    { "id": "app_9f2c41d07a3b5e68", "name": "Notepad++", "kind": "start-menu" },
    { "id": "app_1c88e0a4b2d93f07", "name": "Notes", "kind": "bundle", "icon": "data:image/png;base64,iVBORw0KGgo…" }
  ]
}
```

| Field | |
|---|---|
| `id` | `app_` and 16 hex digits, stable for one source path, so a client can remember it. Never a path or a command. |
| `name` | The shortcut, bundle or `.desktop` name. Sorted by name, one entry per name, uninstallers and readmes left out, at most 2000 entries. |
| `kind` | `start-menu` (a Windows `.lnk`), `app-path` (a program registered under App Paths), `bundle` (a macOS `.app`) or `desktop` (a Linux `.desktop` entry). |
| `icon` | A small PNG `data:` URL. **Omitted** when the scan found none; clients must cope without it. |

The scan is cached for about a minute. `.desktop` entries that are hidden, not applications or need a terminal are skipped; symlinks are never followed.

### `POST /v1/installed-apps/{id}/launch`

```sh
curl -X POST -H "Authorization: Bearer $DOCKPANDA_TOKEN" \
  http://127.0.0.1:19340/v1/installed-apps/app_9f2c41d07a3b5e68/launch
```

```json
{ "launched": true, "app": { "id": "app_9f2c41d07a3b5e68", "name": "Notepad++", "kind": "start-menu" } }
```

There is no request body. The program to run comes from the scanned catalog entry the `id` names, never from the request, and it is started without a shell: a path, a command line or an unknown id is refused. `202` means the process was started, not that its window is showing yet; to put the window in a panel, wait for it to appear in `GET /v1/apps` (Windows) and embed it as a native panel.

| Status | Code | When |
|---|---|---|
| `202` | | The process was started. |
| `400` | `invalid_app_id` | The id is not shaped like `app_` + 16 hex digits. |
| `401` | `unauthorized` | No or wrong token. |
| `403` | `scope_required` | The grant was not allowed `apps.launch`. |
| `404` | `app_not_found` | Valid shape, not in the catalog. List again. |
| `422` | `unsupported_capability` | This system has no app scanner, or the entry cannot be launched. |
| `500` | `app_launch_failed` | The OS refused to start the program. |

## Panels

A panel descriptor:

```json
{
  "panelId": "win-42",
  "url": "https://example.com/",
  "profileId": "7d3c4f0e-5d57-4c7a-9a0e-6a5d3c2b1f10",
  "profile": "work",
  "visible": true,
  "title": "Example Domain"
}
```

`title` is the page's document title and is an empty string until the page reports one. Panel IDs are valid for the current session only. All panel endpoints return `422 unsupported_capability` when the backend does not manage panels.

### `GET /v1/panels`

Returns an array of panel descriptors.

### `POST /v1/panels`

```sh
dp -X POST http://127.0.0.1:19340/v1/panels \
  -d '{"target":{"type":"web","url":"https://example.com"},"profile":"work","x":0,"y":0,"width":640,"height":480}'
```

| Field | Type | |
|---|---|---|
| `target` | object | **Required.** `{ "type": "web", "url": "…" }`. `{ "type": "native", … }` is defined but unsupported today. |
| `profile` | string | Profile name. Defaults to `default`. |
| `slotId` | string | Optional slot hint for dashboards. |
| `x`, `y`, `width`, `height` | number | Optional. Where to open the panel, in logical pixels inside the launcher window (the same space as a layout item). Give all four or none: a partial or out-of-range set is `400 invalid_geometry`. A **placed** panel opens above the other placed panels and never hides them. |
| `visible` | boolean | Optional, default `true`. `false` opens the panel hidden. |

Returns `201` with the panel descriptor. A backend that cannot place panels answers `422 unsupported_capability` when geometry is sent instead of ignoring it. Without geometry the behavior is unchanged: the panel fills the workspace and hides the previous one.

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

Apply a full layout atomically. Coordinates are logical pixels relative to the workspace content area. Visible rectangles may overlap **only when their `z` differ**: items are applied from the lowest `z` to the highest and the highest is drawn on top and focused. Send the revision you last read **plus one**: the host accepts exactly the next revision and answers `409 revision_conflict` otherwise. Panels named in a layout are *placed*: showing one no longer hides the others.

| Status | Code | When |
|---|---|---|
| `200` | | Applied. Body is the new committed layout. |
| `400` | `invalid_layout` / `layout_invalid` | Bad geometry (negative, non-finite, zero size, out of range), duplicate or empty IDs, more than 128 items. |
| `404` | `panel_not_found` | A panel in the layout no longer exists. |
| `409` | `revision_conflict` | Stale `revision`. |
| `422` | `layout_overlap_unsupported` | Two visible items overlap and have the same `z`. |

### `POST /v1/panels/{id}/actions`

```sh
dp -X POST http://127.0.0.1:19340/v1/panels/win-42/actions -d '{"action":"maximize"}'
```

`action` is one of `focus`, `hide`, `show`, `maximize`, `close`, `back`, `forward`, `reload`, `stop` or `navigate`. Returns `200` with the descriptor after the action.

`navigate` also needs a `url` (absolute `http://` or `https://`); the other actions ignore it:

```sh
dp -X POST http://127.0.0.1:19340/v1/panels/win-42/actions \
  -d '{"action":"navigate","url":"https://docs.example.com/"}'
```

`back`, `forward`, `reload` and `stop` act on the panel's history and loading state. They return as soon as the command is sent; watch [`panel.navigated`](./events#event-types) for the result.

Errors: `400 invalid_request` (unknown action, or `navigate` without `url`), `400 invalid_url`, `404 panel_not_found`, `500 panel_action_failed`.

## Window

### `PUT /v1/window/fullscreen`

```sh
dp -X PUT http://127.0.0.1:19340/v1/window/fullscreen -d '{"enabled":true}'
```

```json
{ "enabled": true }
```

The response is the **actual** state after the change. Errors: `400 invalid_request`, `422 unsupported_capability`, `500 fullscreen_failed`.

## Theme

`GET /v1/theme`, `PUT /v1/theme` and `DELETE /v1/theme` read, replace and reset the look of the DockPanda shell: a color `mode` (`light`, `dark` or `system`), CSS custom property `tokens` and an optional `css` stylesheet. A change emits `theme.changed`. The body rules, the token list and examples are in [Theme](./theme).

```sh
dp -X PUT http://127.0.0.1:19340/v1/theme -d '{"mode":"dark","tokens":{"--accent":"#ff6600"}}'
```

```json
{ "mode": "dark", "tokens": { "--accent": "#ff6600" } }
```

Errors: `400 invalid_request` (the stored theme is unchanged), `401 unauthorized`. Any connected app may use it.

## App manifests

Each shortcut has one declarative [app manifest](./manifest) that holds all of its settings. Read, replace and patch it, check one without saving, or create shortcuts from a manifest or a template:

```sh
dp http://127.0.0.1:19340/v1/shortcuts/$ID/manifest
dp -X PATCH http://127.0.0.1:19340/v1/shortcuts/$ID/manifest -d '{"display":{"autoHideSidebar":true}}'
dp -X POST http://127.0.0.1:19340/v1/manifests/validate -d '{"name":"Board","url":"https://board.example.com"}'
dp -X POST http://127.0.0.1:19340/v1/shortcuts/from-template -d '{"templateId":"kiosk","overrides":{"url":"https://status.example.com"}}'
```

Errors: `400 invalid_manifest` with `details: [{ pointer, message }]`, `404 shortcut_not_found`, `404 profile_not_found`, `404 template_not_found`, `401 unauthorized`. A rejected write changes nothing. Fields, limits, templates and the actions of shortcut keys are in [App manifest](./manifest).

## Connect

How a site or app gets its own key without a copied token. The user answers **Allow** or **Deny** in DockPanda. See [Connect a site or app](../guide/connect-a-site) for the flow and the [SDK](./sdk#dockpanda-connect-options) call that wraps it.

### `POST /v1/connect`

No bearer token. A browser page is identified by its `Origin` header; a local script sends `{"name": "...", "kind": "local"}` and no `Origin`. `name` is 1 to 64 characters and is shown on the card (for a browser page it defaults to the origin).

```sh
curl -X POST http://127.0.0.1:19340/v1/connect \
  -H "Content-Type: application/json" \
  -d '{"name":"Backup script","kind":"local"}'
```

```json
{ "requestId": "3f0c2c1e-8b0e-4a35-9a5e-2f8f3a6b7c10" }
```

#### Scopes

Add `"scopes": ["apps.launch"]` to ask for more than the basics. The card then lists the extra permission, and Allow grants it. Connecting again **adds** scopes to the ones the origin already has and never removes any; **Disconnect** removes them all. Unknown names are refused with `400 invalid_scopes`.

| Scope | Allows |
|---|---|
| `apps.launch` | [`GET /v1/installed-apps`](#get-v1-installed-apps) and [`POST /v1/installed-apps/{id}/launch`](#post-v1-installed-apps-id-launch) |

A grant made without scopes keeps working for everything else. A browser page that holds the master token through the dashboard bridge is held to the scopes of its own origin's grant.

| Status | Code | When |
|---|---|---|
| `202` | | The request is waiting for the user. Emits `connect.requested` on [events](./events). |
| `400` | `invalid_request` | Body is not a JSON object. |
| `400` | `origin_required` | No `Origin` header and no `{"kind": "local", "name": …}`. |
| `400` | `invalid_origin` | The `Origin` header is not an HTTP(S) origin (for example `null`). |
| `400` | `invalid_name` | `name` is empty, too long or has control characters. |
| `429` | `request_pending` | Another request is waiting for the user. Try again shortly. |
| `429` | `recently_denied` | The user denied this origin in the last 24 hours. `Retry-After` says how many seconds remain. |

### `GET /v1/connect/{requestId}`

No bearer token. Long-polls for up to 25 seconds, then answers `pending`, so call it in a loop. It answers only the requester that made the request (the same `Origin`, or no `Origin` for a local script); anyone else gets `404 request_not_found`.

```json
{ "status": "pending" }
{ "status": "allowed", "token": "dpg_…" }
{ "status": "denied" }
```

The `token` is returned **exactly once**, on the first poll after Allow. A later poll answers `{ "status": "allowed" }` without it. An unanswered request expires after three minutes and reads as `denied`. After a while the request is forgotten (`404 request_not_found`).

### Using a grant token

A grant token is a bearer token for one origin. It works for every endpoint except grant management. It is accepted only from the origin it was issued to (a local script's token only without an `Origin` header); from any other origin it gets `401 unauthorized`.

## Grants

### `GET /v1/grants`

Everything the user allowed. Needs the **master token** and no `Origin` header (a connected app cannot list or revoke others).

```json
{
  "grants": [
    { "origin": "https://app.example.com", "name": "My dashboard", "local": false,
      "createdAt": 1796400000, "lastUsedAt": 1796403600, "hasToken": true, "scopes": ["apps.launch"] }
  ]
}
```

`createdAt` and `lastUsedAt` are Unix seconds. `hasToken` is `false` for a website migrated from the old pairing list: it can call the API only after it connects again. `scopes` lists the extra permissions the user allowed (empty for none). Token hashes are never returned.

### `DELETE /v1/grants?origin=<origin>`

Revokes one grant (`204`). Its token stops working at once and its event streams end. Same authentication as `GET`. `404 grant_not_found` when there is none. A local script's origin is `local:<lowercase name>`.

## Events

### `GET /v1/events`

Server-Sent Events stream of panel lifecycle and browsing events (`panel.navigated`, `panel.title`, `panel.newWindow`). See [Events](./events).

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

These routes exist so clients get a clear answer: they return `422 unsupported_capability` on current backends. (`GET /v1/apps` and `GET /v1/apps/{id}/windows`, the running apps with embeddable windows, answer on Windows only.)

| Route | Purpose |
|---|---|
| `GET`/`POST /v1/panels/{id}/notification-permission` | Notification permission per panel. |
| `PUT /v1/panels/{id}/notification-policy` | Delivery policy (`os`, `dashboard`, `silent`). |
| `PUT /v1/panels/{id}/audio` | Mute a panel. |
| `POST /v1/audio/cues/{id}/play` | Play a registered cue. |
