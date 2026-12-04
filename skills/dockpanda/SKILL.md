---
name: dockpanda
description: Use when code must open, arrange or watch web pages in DockPanda — the desktop launcher with profiles, panels and a loopback HTTP API — e.g. "open this URL in DockPanda", "build a dashboard with tabs on DockPanda", "add a server/app to the dock", "listen for new windows", or when writing against @dockpanda/sdk or http://127.0.0.1:19340/v1.
---

# DockPanda

DockPanda runs on the user's computer and exposes a **loopback API** at `http://127.0.0.1:19340/v1`.
Every call needs `Authorization: Bearer <token>` (Local API dialog in the app). Browser pages may
call it only from a **paired origin** (Local API → Paired websites), otherwise `403 origin_not_allowed`.
A paired page opened by DockPanda as its dashboard gets `window.__DOCKPANDA__ = {endpoint, token}`,
so it needs no token at all: `DockPandaClient.fromWindow()`.

Zero-setup alternative from any web page or app: the link `dockpanda://open?url=<encoded>&profile=<name>`.

## SDK (no npm account needed)

```sh
# from the GitHub release (replace the version)
npm install https://github.com/yogasw/DockPanda/releases/download/v0.3.0/dockpanda-sdk-0.3.0.tgz
```

```js
import { DockPandaClient } from "@dockpanda/sdk";
const dp = new DockPandaClient({ token: process.env.DOCKPANDA_TOKEN }); // or DockPandaClient.fromWindow()
await dp.open({ url: "https://example.com", profile: "work" });          // → { windowId, profile }
```

| Area | Calls |
|---|---|
| Windows | `open({url, profile?})` |
| Profiles | `profiles.list()`, `profiles.create(name)` |
| Shortcuts (dock / installed apps) | `shortcuts.list()`, `create({name, url, profile?, fullscreen?, icon?, themeColor?, standalone?, isolated?})`, `update(id, changes)`, `remove(id)`, `open(id)` |
| Inspect a site | `apps.inspect(url)` → `{name, shortName, startUrl, display, themeColor, icon, hasManifest}` |
| Panels (tabs) | `panels.list()`, `open({url, profile?, x?, y?, width?, height?, visible?})`, `navigate(id, url)`, `back/forward/reload/stop(id)`, `focus/hide/show/maximize/close(id)` |
| Layout | `panels.getLayout()` → `{revision, items}`; `panels.setLayout({revision: read + 1, items})` — list EVERY panel once; overlapping panels need different `z` |
| Paired websites | `origins.list()`, `origins.set([...])` |
| Window | `window.setFullscreen(bool)`, `capabilities.get()` |
| Events (SSE) | `for await (const e of dp.events.subscribe()) …` — `panel.opened/changed`, `panel.navigated {url}`, `panel.title {title}`, `panel.newWindow {url}` (popups: open them as a tab yourself) |

Errors reject with `{status, code}`: `unauthorized`, `origin_not_allowed`, `invalid_url`, `profile_not_found`,
`layout_revision_conflict` (re-read the layout and retry), `unsupported_operation` (check `capabilities`).

## Rules of thumb

- Read `capabilities.get()` first; mobile and some desktops report panels/fullscreen/extensions unavailable.
- Native panels sit above the dashboard page: hide them (`setLayout` with `visible:false`) while your own popovers are open.
- Never log or persist the token outside the user's machine.
- Full reference: https://yogasw.github.io/DockPanda/ · machine-readable: https://yogasw.github.io/DockPanda/llms.txt · OpenAPI: `contracts/openapi.yaml`.
