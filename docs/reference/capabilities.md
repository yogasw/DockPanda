# Capabilities

Not every backend can do everything. `capabilities.get()` tells a page what the running backend supports, and why when it does not. Check it before calling backend-dependent operations.

```js
const { features } = await dockpanda.capabilities.get();
```

```json
{
  "apiVersion": 1,
  "features": {
    "profiles":      { "available": true },
    "windows":       { "available": true },
    "shortcuts":     { "available": true },
    "events":        { "available": true },
    "appInspect":    { "available": true },
    "theme":         { "available": true },
    "manifest":      { "available": true },
    "panels":        { "available": true },
    "panelLayout":   { "available": true },
    "panelZoom":     { "available": true },
    "panelChrome":   { "available": true },
    "panelGesture":  { "available": true },
    "fullscreen":    { "available": true },
    "installedApps": { "available": true },
    "apps":          { "available": false, "reason": "This backend capability is not implemented yet" },
    "nativeWindows": { "available": false, "reason": "This backend capability is not implemented yet" },
    "notifications": { "available": false, "reason": "This backend capability is not implemented yet" },
    "audio":         { "available": false, "reason": "This backend capability is not implemented yet" },
    "recipes":       { "available": false, "reason": "This backend capability is not implemented yet" },
    "extensions":    { "available": false, "reason": "This backend capability is not implemented yet" }
  }
}
```

## Features

| Feature | Covers | Status in the desktop app |
|---|---|---|
| `profiles` | `/v1/profiles` | Available |
| `windows` | `POST /v1/windows` | Available |
| `shortcuts` | `/v1/shortcuts` | Available |
| `events` | `GET /v1/events` | Available |
| `theme` | `/v1/theme`, `theme.changed` | Available |
| `manifest` | `/v1/shortcuts/{id}/manifest`, `/v1/manifests/validate`, `/v1/templates`, `shortcut.manifest.changed` | Available |
| `panels` | `/v1/panels`, panel actions | Available when the host manages panels |
| `panelLayout` | `/v1/panels/layout`, panel placement and overlap by `z` | Available when the host supports layout |
| `panelZoom` | the optional `zoom` of a layout item (page zoom of the panel) | Available when the host supports layout |
| `panelChrome` | the `chrome` option of `panels.open` (a header drawn inside a page panel), `chrome.button`, `panel.moved`, `panel.resized` | Available in the desktop app |
| `panelGesture` | `panels.beginGesture`, `panels.endGesture`, `panels.gesture` | Available in the desktop app |
| `fullscreen` | `PUT /v1/window/fullscreen` | Available when the host manages panels |
| `installedApps` | `/v1/installed-apps` (list and launch OS apps) | Available on Windows, macOS and Linux |
| `apps`, `nativeWindows` | Native application panels | Not available yet |
| `notifications`, `audio` | Per-panel notification and audio control | Not available yet |
| `recipes` | Site integration packages | Not available yet |
| `extensions` | Chrome extensions | Not available through this API yet. See [Extensions](../guide/extensions) |

`reason` is a human-readable explanation, for logs or UI, and is not a stable code.

## Handling unavailable features

Calling an operation whose capability is unavailable returns:

```json
{ "error": { "code": "unsupported_capability", "message": "Panel management is unavailable" } }
```

with HTTP `422`. A robust client reads capabilities once, hides UI it cannot serve, and still handles the `422`.

```js
const { features } = await client.capabilities.get();
if (features.panelLayout?.available) {
  await client.panels.setLayout(layout);
}
```

## Mobile backends

On Android and iOS DockPanda runs in single-page mode. `panels`, `panelLayout` and `fullscreen` report `available: false` with a reason, and the matching endpoints return `422 unsupported_capability`. Profiles, shortcuts, windows and the SDK otherwise work. See [Android and iOS](../guide/mobile).
