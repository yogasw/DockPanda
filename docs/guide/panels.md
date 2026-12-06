# Panels & layout

A panel is a web page embedded inside the launcher's main window. Panels replace separate OS windows so you keep one workspace.

## Lifecycle

| Action | Effect |
|---|---|
| `focus` | Bring the panel to the front. |
| `hide` / `show` | Hide the panel without ending its session, then bring it back. |
| `maximize` | Make one panel fill the workspace area. |
| `freeze` | Hide a page panel and stop it. On Windows the page is suspended and keeps its state; elsewhere its media is paused (a YouTube Music tab goes quiet). |
| `unfreeze` | Show a frozen panel again. |
| `close` | Release the panel and its webview. Closing a dashboard also closes the panels it placed (see [Build your own in-app browser](./build-a-browser#windows-belong-to-their-dashboard)). |

Panel IDs live for **one session only**: they are reported by `GET /v1/panels` and are not stable across restarts. On the wire, the `windowId` returned by `POST /v1/windows` is the same identifier as `panelId`.

## Open a panel

```js
await dockpanda.panels.open({ url: "https://example.com", profile: "work" });
```

`slotId` is optional. Native app targets (`{"type":"native"}`) are defined in the contract but return `422 unsupported_capability` on current backends.

## Layout

A dashboard decides where panels go. Read the committed layout, change it, and send it back as one atomic, revisioned update:

```json
{
  "revision": 3,
  "items": [
    { "id": "win-1", "x": 0,   "y": 0, "width": 640, "height": 720, "z": 1, "visible": true },
    { "id": "win-2", "x": 640, "y": 0, "width": 640, "height": 720, "z": 2, "visible": true }
  ]
}
```

Rules enforced by the API:

- Coordinates are logical pixels relative to the workspace content area.
- Visible rectangles may overlap **only when their `z` differ**; the higher `z` is drawn on top. Two overlapping visible panels with the same `z` are refused (`422 layout_overlap_unsupported`). See [Build your own in-app browser](./build-a-browser#windows-and-stacking) for how stacking is applied per platform.
- Values must be finite, `x`/`y` ≥ 0, `width`/`height` > 0, and the rectangle must stay within 16,384 px.
- At most 128 items, with unique non-empty IDs.
- `zoom` is optional: the page zoom of that panel, from 0.25 to 5 (1 is 100 %). A dashboard that scales a panel together with its own window sets it to the scale it draws the window at, so the page keeps its layout instead of reflowing into the smaller box. Leave it out to leave the zoom alone. Check the `panelZoom` capability first; older hosts ignore the field.
- Send the `revision` you read **plus one**. Any other value returns `409 revision_conflict`; re-read and retry. The revision also moves when DockPanda changes the layout itself (a window resize, fullscreen, Home, a panel closing), so write what you just read, not an older copy.
- A panel that no longer exists returns `404 panel_not_found`.

See the [SDK](../reference/sdk) for every function, and [Events](../reference/events) to react to panel changes.
