# Bridge operations

DockPanda has no network API and no tokens. A page opened **inside DockPanda** gets `window.dockpanda`, and the [SDK](./sdk) calls named operations through it. The host knows the page by its real origin (read from the webview, never from the page), checks that origin's [permission](../guide/connect-a-site), and runs the operation in-process.

Pages in an ordinary browser, and Node scripts, have no bridge: `DockPanda.available` is `false` and every call rejects with `unavailable`. The only way in from outside is the one-way `dockpanda://open?url=...&profile=...` link.

## Calling

```js
await window.dockpanda.call("shortcuts.update", { path: { id }, body: { name: "Docs" } });
```

`path` fills the `{name}` parts of the operation's path; `body` is the JSON body. The result is the operation's JSON, or the call rejects with an `Error` that has `code`, and when the operation gave them, `status` and `details`. Prefer the SDK, which has one typed method per operation.

## Operations

The shapes of requests and results are the ones in `contracts/openapi.yaml` and `contracts/fixtures/` (the path column below is only their name for the handler). `contracts/bridge-operations.json` is this list as data.

| Operation | Handler |
|---|---|
| `capabilities.get` | `GET /v1/capabilities` |
| `profiles.list` | `GET /v1/profiles` |
| `profiles.create` | `POST /v1/profiles` |
| `windows.open` | `POST /v1/windows` |
| `shortcuts.list` | `GET /v1/shortcuts` |
| `shortcuts.create` | `POST /v1/shortcuts` |
| `shortcuts.update` | `PATCH /v1/shortcuts/{id}` |
| `shortcuts.remove` | `DELETE /v1/shortcuts/{id}` |
| `shortcuts.open` | `POST /v1/shortcuts/{id}/open` |
| `shortcuts.addProfile` | `POST /v1/shortcuts/{id}/profiles` |
| `shortcuts.removeProfile` | `DELETE /v1/shortcuts/{id}/profiles/{profileId}` |
| `shortcuts.createFromTemplate` | `POST /v1/shortcuts/from-template` |
| `shortcuts.createDesktopShortcut` | `POST /v1/shortcuts/{id}/desktop-shortcut` |
| `settings.get` | `GET /v1/settings` |
| `settings.set` | `PUT /v1/settings` |
| `manifest.get` | `GET /v1/shortcuts/{id}/manifest` |
| `manifest.set` | `PUT /v1/shortcuts/{id}/manifest` |
| `manifest.patch` | `PATCH /v1/shortcuts/{id}/manifest` |
| `manifest.validate` | `POST /v1/manifests/validate` |
| `manifest.schema` | `GET /v1/manifest/schema` |
| `templates.list` | `GET /v1/templates` |
| `theme.get` | `GET /v1/theme` |
| `theme.set` | `PUT /v1/theme` |
| `theme.reset` | `DELETE /v1/theme` |
| `apps.list` | `GET /v1/apps` |
| `apps.inspect` | `POST /v1/apps/inspect` |
| `apps.windows` | `GET /v1/apps/{id}/windows` |
| `installedApps.list` | `GET /v1/installed-apps` |
| `installedApps.launch` | `POST /v1/installed-apps/{id}/launch` |
| `panels.list` | `GET /v1/panels` |
| `panels.open` | `POST /v1/panels` |
| `panels.action` | `POST /v1/panels/{id}/actions` |
| `panels.beginGesture` | `POST /v1/panels/gesture/begin` |
| `panels.endGesture` | `POST /v1/panels/gesture/end` |
| `panels.getLayout` | `GET /v1/panels/layout` |
| `panels.setLayout` | `PATCH /v1/panels/layout` |
| `window.get` | `GET /v1/window` |
| `window.action` | `POST /v1/window/actions` |
| `window.setAlwaysOnTop` | `PUT /v1/window/always-on-top` |
| `window.setSize` | `PUT /v1/window/size` |
| `window.setPosition` | `PUT /v1/window/position` |
| `window.setFullscreen` | `PUT /v1/window/fullscreen` |
| `notifications.getPermission` | `GET /v1/panels/{id}/notification-permission` |
| `notifications.requestPermission` | `POST /v1/panels/{id}/notification-permission` |
| `notifications.setPolicy` | `PUT /v1/panels/{id}/notification-policy` |
| `audio.setMuted` | `PUT /v1/panels/{id}/audio` |
| `audio.playCue` | `POST /v1/audio/cues/{id}/play` |
| `events.poll` | `GET (answered by DockPanda itself)` |
| `network.get` | `GET (answered by DockPanda itself)` |

`events.poll` takes `{ lastEventId?, waitMs? }` (at most 30 seconds) and answers `{ events: [...] }`; the SDK's `events.subscribe()` loops over it. `network.get` answers `{ state, online, hint }` (see [Offline](../guide/offline)); a change is also delivered as a `network.changed` event.

## Permissions and errors

The first time a page from an origin uses the SDK, DockPanda shows one **Allow / Don't allow** card for that origin and remembers the answer. Allow means every function works for the origin; Don't allow means every call rejects with `permission_denied`. Nothing works before the user answers. The decision can be flipped later with **This site** in the ⋯ menu.

| `error.code` | Meaning |
|---|---|
| `permission_denied` | The user chose Don't allow (or blocked the site later). |
| `permission_timeout` | Nobody answered the card in 3 minutes; nothing is remembered. |
| `origin_unsupported` | The page has no http(s) origin (`file:`, `about:`, `null`). |
| `unknown_operation` | No such operation. |
| `invalid_arguments` | `path` or `body` is missing or malformed. |
| `unavailable` | Not inside DockPanda (SDK side). |
| `timeout` | DockPanda did not answer in time (page side). |

Operations keep their own stable codes (for example `profile_not_found`, `shortcut_not_found`, `invalid_manifest` with `details`, `layout_revision_conflict`, `unsupported_capability`, `app_not_found`).
