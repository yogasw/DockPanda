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

## Panel header (chrome)

A page panel can carry a window header that Panda draws **inside the panel's own webview**, so header and content are one component and move together with no round trip to your page per frame. Ask for it with the `chrome` option of `panels.open` (check the `panelChrome` capability first):

```js
await dockpanda.panels.open({
  url: "https://example.com",
  x: 40, y: 24, width: 640, height: 480,
  chrome: {
    title: "Notes",
    buttons: [{ id: "add", label: "Add", icon: "plus" }, { id: "reload", icon: "reload" }],
    theme: "auto",
  },
});
```

| Field | Meaning |
|---|---|
| `title` | Up to 200 characters. Defaults to the page's document title and follows it. |
| `buttons` | At most 16. Each has a unique `id` (1 to 64 characters) and a `label`, an `icon`, or both. `icon` is a built-in (`back`, `forward`, `reload`, `close`, `menu`, `pin`, `settings`, `plus`) or a short glyph. A click is reported as a `chrome.button` event. |
| `theme` | `auto` (the page's color scheme, the default), `light` or `dark`. |
| `script` | At most 64 KB of JavaScript that runs once the header exists, as the body of a function `(header, emit)`: `header` is the header bar element and `emit(id)` reports a `chrome.button` event. Append a `<style>` element to `header` to restyle it, or set the CSS variables `--dp-chrome-bg`, `--dp-chrome-fg`, `--dp-chrome-muted`, `--dp-chrome-line`, `--dp-chrome-hover`, `--dp-chrome-accent` and `--dp-chrome-radius` on the page. The page itself never sees the script or its handle. |

The header is 32 px tall and the page is pushed down by that much. Dragging the header moves the panel and the grip in the bottom-right corner resizes it (never smaller than 160 × 100 px, never past the 16,384 px layout limit). The host places the panel itself while the pointer moves, records the new rectangle in the layout (the revision moves like any other layout change) and reports it as `panel.moved` or `panel.resized`. While a drag runs, a `setLayout` that names that panel keeps the rectangle the drag has. The header's menu has **Freeze** and **Unfreeze**, reported as `panel.changed` with `frozen` and `unfrozen`.

`chrome` applies to page panels only: a `nativeWindow` panel answers `400 invalid_request`, an invalid header (too many buttons, a duplicate or empty button id, text or script too long) answers `400 invalid_chrome`, and a host that cannot draw one answers `422 unsupported_capability`.

## Canvas gestures

A dashboard that pans or zooms a canvas of panels moves every page on every frame, which stutters and lets panels trail behind the canvas. Wrap the gesture instead (check the `panelGesture` capability first):

```js
await dockpanda.panels.beginGesture();   // placed panels become light placeholders
// ...on every pointer move:
await dockpanda.panels.setLayout(nextLayout);
// ...when the pointer is released:
await dockpanda.panels.endGesture();     // real webviews return at the final layout
```

- `beginGesture` hides the panels the dashboard placed behind placeholders (a themed box with the panel's title). The page that follows the launcher window is never hidden. `setLayout` still commits at once and moves the revision as usual; the placeholders follow it, coalesced to one update per animation frame.
- `endGesture` places the real webviews at the last layout and removes the placeholders. Both calls are idempotent, and both answer `{ "active": true | false, "timeoutMs": 2000 }`.
- A gesture that gets no `setLayout` and no new `beginGesture` for `timeoutMs` (2 seconds) ends by itself, so a crashed or forgetful page never leaves its panels hidden. A `panels.gesture` event reports the begin, the end and a timeout.

See the [SDK](../reference/sdk) for every function, and [Events](../reference/events) to react to panel changes.
