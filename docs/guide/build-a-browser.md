# Build your own in-app browser <Badge type="tip" text="new" />

DockPanda can be the only browser you use. A web dashboard (your own, or a hosted one such as wick's Office) draws the browser chrome itself, with windows, tabs, an address bar and a new-window button, and asks DockPanda to show real web pages underneath. This guide shows how the pieces fit and ends with a complete small example.

You need:

- DockPanda desktop with the Local API running.
- A dashboard page served from an origin you control, [connected](./connect-a-site) to DockPanda.
- The [SDK](../reference/sdk), or plain `fetch` against the [Local API](../reference/api).

## The model

| Browser idea | DockPanda object |
|---|---|
| A tab | One **panel**. Its page, history and cookies live in the panel's webview and profile. |
| A window | A group of tabs your dashboard keeps, drawn at a rectangle with a `z` value. Only the active tab's panel is visible. |
| The address bar and buttons | Your dashboard's own HTML. It calls `panels.navigate`, `back`, `forward`, `reload` and `stop`. |
| Page title and URL | Events (`panel.title`, `panel.navigated`) and the panel descriptor. |
| `window.open`, `target="_blank"` | A `panel.newWindow` event. Your dashboard opens a tab. |

DockPanda does not draw any chrome for these panels. The dashboard is itself a panel (opened from a shortcut), so the browser pages are other panels laid out on top of it.

## The dashboard bridge

A page needs the endpoint and token to call the API. Copying a token by hand is awkward, so DockPanda hands it over when it opens the dashboard.

1. Connect the dashboard's origin once: call `DockPanda.connect({ name })` from the page and click **Allow** (see [Connect a site or app](./connect-a-site)).
2. Create a shortcut for the dashboard with `dashboard: true`:

   ```js
   await client.shortcuts.create({
     name: "Office",
     url: "https://office.example.com/",
     dashboard: true,
   });
   ```

3. Open that shortcut. In the page:

   ```js
   import { DockPandaClient } from "@dockpanda/sdk";
   const dockpanda = DockPandaClient.fromWindow(); // reads window.__DOCKPANDA__
   ```

`window.__DOCKPANDA__` is `{ endpoint, token, version }`. `fromWindow()` throws if it is missing, which is the signal to show "open this page from DockPanda" instead of a broken UI.

### Security model

- **Two conditions, both required.** The panel must come from a shortcut with `dashboard: true`, and the page's `location.origin` must equal a connected origin. The origin check runs **inside the injected script, before anything is defined**, on every document load. A dashboard that redirects to another site loses the bridge on that document.
- **Main frame only.** The script runs in the top-level document of that panel, not in iframes, so an embedded third-party frame never sees it.
- **The object is frozen, not enumerable and not configurable.** Page code cannot replace or delete it, and it does not show up in `Object.keys(window)`.
- **No new power.** A page on a connected origin could already call the API with its own key. The bridge only saves the Allow click. It is the master bearer token, and replacing it under **Connected apps → Advanced (for developers)** revokes it.
- **Connect only sites you control.** Anything running on a connected origin, including its third-party scripts, can read the token and drive DockPanda. Treat Allow like granting that site your workspace.
- **Pages you browse get nothing.** The panels your dashboard opens are ordinary remote pages with no access to DockPanda's commands or the API token. DockPanda reads their title, URL and new-window requests through native hooks, not by running code for the page.
- **Snapshots.** The connected origins and the token are captured when the panel opens. After you connect a site, disconnect one or replace the token, reopen the dashboard shortcut.
- Mobile (Android and iOS) runs in single-page mode and has no panels, so there is no bridge there.

## Windows and stacking

A dashboard draws its own windows, so panels must be allowed to overlap. Visible panels may overlap when their `z` values differ: the layout is applied from the lowest `z` to the highest, and the highest is shown on top and focused. Two overlapping visible panels with the **same** `z` are still refused with `422 layout_overlap_unsupported`.

A typical layout has the dashboard panel at the bottom and one panel per visible window above it:

```json
{
  "revision": 5,
  "items": [
    { "id": "dashboard", "x": 0,   "y": 0,  "width": 1440, "height": 800, "z": 0, "visible": true },
    { "id": "tab-a1",    "x": 40,  "y": 80, "width": 700,  "height": 500, "z": 1, "visible": true },
    { "id": "tab-b1",    "x": 300, "y": 160,"width": 700,  "height": 500, "z": 2, "visible": true },
    { "id": "tab-a2",    "x": 40,  "y": 80, "width": 700,  "height": 500, "z": 1, "visible": false }
  ]
}
```

Leave room in each window rectangle for your own title bar and tab strip; the panel covers only the page area. Hidden panels (`visible: false`) are ignored by the overlap check, which is how background tabs work.

Layout rules to remember:

- The layout must list **every** panel once, including the dashboard.
- Send the `revision` you read **plus one**; on `409 revision_conflict` read again and retry.
- Panels named in a layout, or opened with a place (below), are *placed*: showing or focusing one does not hide the others. Panels opened the old way still fill the workspace and hide the previous one.

::: warning Stacking depends on the platform
The desktop toolkit has no call to reorder child webviews. DockPanda applies the layout in ascending `z` and shows each panel in that order, so the last one shown is the topmost, but the final stacking is up to the operating system's compositor. Verify overlap on each platform you ship to. Where a platform keeps creation order instead, avoid depending on overlap for essential content: tile windows, or hide the panels that are fully covered.
:::

## Open a panel at a place

`POST /v1/panels` accepts optional `x`, `y`, `width`, `height` and `visible`, in logical pixels inside the launcher window (the same space as a layout item). Give all four of `x`, `y`, `width`, `height` or none.

```js
const panel = await dockpanda.panels.open({
  url: "https://example.com",
  profile: "work",
  x: 40, y: 80, width: 700, height: 500,
});
// { panelId, url, profileId, profile, visible, title }
```

A new placed panel opens above the other placed panels. Opening with `visible: false` makes a background tab.

## Navigate and read state

```js
await dockpanda.panels.navigate(panel.panelId, "https://docs.example.com/");
await dockpanda.panels.back(panel.panelId);
await dockpanda.panels.forward(panel.panelId);
await dockpanda.panels.reload(panel.panelId);
await dockpanda.panels.stop(panel.panelId);
```

These return as soon as the command is sent. Follow the result through events:

| Event | `payload` | Use it for |
|---|---|---|
| `panel.navigated` | `{ url }` | The address bar. Fires for every committed navigation, including redirects and link clicks. Not for `history.pushState` inside a single-page app. |
| `panel.title` | `{ title }` | The tab label. |
| `panel.newWindow` | `{ url, disposition: "tab" }` | Open a new tab. |

`GET /v1/panels` returns the current `url` and `title` for each panel, so a dashboard that reloads can rebuild its tabs from it.

## New windows

A page calling `window.open` or following a `target="_blank"` link never opens the operating system's browser.

- If your dashboard is connected to `/v1/events`, DockPanda denies the native popup and sends `panel.newWindow`. You open the tab, in the window you choose.
- If no client is connected, DockPanda opens the URL as a new panel in the same profile, so the link still works.

Only `http` and `https` URLs are honored.

## A complete small example

One HTML page: windows with tabs, an address bar, a new-window button, and tabs opened from new-window events. It assumes the page is served from a connected origin and opened from a `dashboard: true` shortcut. It keeps one window per call to `newWindow()` and stacks windows by `z`.

```html
<!doctype html>
<meta charset="utf-8" />
<title>Office</title>
<style>
  body { margin: 0; font: 14px system-ui; }
  .bar { position: absolute; display: flex; gap: 4px; padding: 4px; background: #eee; box-sizing: border-box; }
  .bar input { flex: 1; }
  .bar button.active { font-weight: 700; }
  #new { position: absolute; top: 8px; right: 8px; }
</style>
<button id="new">New window</button>
<div id="chrome"></div>

<script type="module">
  import { DockPandaClient } from "https://office.example.com/vendor/dockpanda-sdk.js";

  const dockpanda = DockPandaClient.fromWindow();
  const BAR = 36; // height of each window's own title bar and tab strip
  const windows = []; // { id, x, y, width, height, z, tabs: [{ panelId, url, title }], active }
  const dashboardPanel = (await dockpanda.panels.list()).find(p => p.url.startsWith(location.origin));
  let nextZ = 1;

  async function openTab(win, url, visible = true) {
    const panel = await dockpanda.panels.open({
      url, visible,
      x: win.x, y: win.y + BAR, width: win.width, height: win.height - BAR,
    });
    win.tabs.push({ panelId: panel.panelId, url, title: "" });
    win.active = win.tabs.length - 1;
    await applyLayout();
    render();
  }

  async function newWindow(url = "https://example.com") {
    const n = windows.length;
    const win = { id: n, x: 60 + n * 40, y: 80 + n * 40, width: 720, height: 520, z: nextZ++, tabs: [], active: 0 };
    windows.push(win);
    await openTab(win, url);
  }

  async function raise(win) {
    win.z = nextZ++;
    await applyLayout();
  }

  async function applyLayout() {
    const current = await dockpanda.panels.getLayout();
    const items = [{ id: dashboardPanel.panelId, x: 0, y: 0, width: innerWidth, height: innerHeight, z: 0, visible: true }];
    for (const win of windows) {
      win.tabs.forEach((tab, index) => items.push({
        id: tab.panelId,
        x: win.x, y: win.y + BAR, width: win.width, height: win.height - BAR,
        z: win.z, visible: index === win.active,
      }));
    }
    await dockpanda.panels.setLayout({ revision: current.revision + 1, items });
  }

  const find = panelId => {
    for (const win of windows) {
      const tab = win.tabs.find(t => t.panelId === panelId);
      if (tab) return { win, tab };
    }
  };

  function render() {
    const chrome = document.getElementById("chrome");
    chrome.replaceChildren(...windows.map(win => {
      const bar = Object.assign(document.createElement("div"), { className: "bar" });
      Object.assign(bar.style, { left: win.x + "px", top: win.y + "px", width: win.width + "px", height: BAR + "px", zIndex: win.z });
      win.tabs.forEach((tab, index) => {
        const button = Object.assign(document.createElement("button"), {
          textContent: (tab.title || tab.url).slice(0, 18),
          className: index === win.active ? "active" : "",
        });
        button.onclick = async () => { win.active = index; await raise(win); render(); };
        bar.append(button);
      });
      const active = win.tabs[win.active];
      const address = Object.assign(document.createElement("input"), { value: active?.url ?? "" });
      address.onkeydown = e => e.key === "Enter" && dockpanda.panels.navigate(active.panelId, address.value);
      const back = Object.assign(document.createElement("button"), { textContent: "‹", onclick: () => dockpanda.panels.back(active.panelId) });
      const reload = Object.assign(document.createElement("button"), { textContent: "⟳", onclick: () => dockpanda.panels.reload(active.panelId) });
      const plus = Object.assign(document.createElement("button"), { textContent: "+", onclick: () => openTab(win, "https://example.com") });
      bar.prepend(back, reload);
      bar.append(address, plus);
      return bar;
    }));
  }

  document.getElementById("new").onclick = () => newWindow();

  // Keep tabs in sync with what the pages do. Start listening before the first
  // page opens, so a new-window request is never answered by the fallback panel.
  async function watch() {
    for await (const event of dockpanda.events.subscribe()) {
      const hit = find(event.panelId);
      if (event.type === "panel.navigated" && hit) hit.tab.url = event.payload.url;
      if (event.type === "panel.title" && hit) hit.tab.title = event.payload.title;
      if (event.type === "panel.newWindow" && hit) await openTab(hit.win, event.payload.url);
      render();
    }
  }

  watch();
  await newWindow();
</script>
```

The example keeps the pieces in one file on purpose. A real dashboard adds closing tabs (`panels.close`, then a layout without that panel), dragging windows (update `x`/`y`, then `applyLayout`) and a profile picker (the `profile` option of `panels.open`).

::: tip Closing panels
After `panels.close(id)`, send a layout that no longer lists that panel, or the layout will be refused with `400 invalid_layout` because it must include every existing panel once.
:::

## Checklist

- [ ] Dashboard origin connected; dashboard opened from a shortcut with `dashboard: true`.
- [ ] Every layout lists every panel, uses `revision + 1`, and gives overlapping visible panels different `z`.
- [ ] You subscribed to `/v1/events` before pages can open windows, so `panel.newWindow` reaches you instead of a fallback panel.
- [ ] You checked stacking on each platform you ship to.

See also: [Panels & layout](./panels), [Events](../reference/events), [Local API](../reference/api), [SDK](../reference/sdk).
