---
name: dockpanda
description: Use when code must open, arrange or watch web pages in DockPanda — the desktop launcher with profiles, panels and a loopback HTTP API — e.g. "open this URL in DockPanda", "build a dashboard with tabs on DockPanda", "add a server/app to the dock", "listen for new windows", or when writing against @dockpanda/sdk or http://127.0.0.1:19340/v1.
---

# DockPanda

DockPanda runs on the user's computer and exposes a **loopback API** at `http://127.0.0.1:19340/v1`.
Never ask the user to copy a token. Call `await DockPanda.connect({ name })`: DockPanda shows the user a card
(app name, origin, what it may do) with **Allow** and **Deny**, and the call returns a ready client after Allow.
The key is per origin, saved in `localStorage` (`dockpanda.grant`), checked on every connect and asked for again
when the user disconnects the app (Connected apps in the shell menu).

Zero-setup alternative from any web page or app: the link `dockpanda://open?url=<encoded>&profile=<name>`.

## SDK (no npm account needed)

```sh
# from the GitHub release (replace the version)
npm install https://github.com/yogasw/DockPanda/releases/download/v0.3.0/dockpanda-sdk-0.3.0.tgz
```

```html
<!-- or, in a page with no build step: one ES module from jsDelivr (pin a release tag) -->
<script type="module">
  import { DockPanda } from "https://cdn.jsdelivr.net/gh/yogasw/DockPanda@v0.3.0/sdk/src/index.js";
</script>
```

```js
import { DockPanda } from "@dockpanda/sdk";
const dp = await DockPanda.connect({ name: "My dashboard" });  // asks the user once
await dp.open({ url: "https://example.com", profile: "work" }); // → { windowId, profile }
```

`connect()` options: `name` (required, shown on the card), `storage` (anything with getItem/setItem/removeItem;
Node has no localStorage, so pass one to keep the key between runs), `timeoutMs` (default 180000), `signal`, `baseUrl`, `fetch`.
It rejects with `error.code`: `denied` (user said no, or said no in the last 24 h: do not retry in a loop, tell the user),
`timeout`, `busy` (another app has a card open: retry shortly), `unavailable` (DockPanda is not running), `aborted`.
Inside a dashboard that DockPanda opened for a connected origin it returns at once from `window.__DOCKPANDA__`.

| Area | Calls |
|---|---|
| Windows | `open({url, profile?})` |
| Profiles | `profiles.list()`, `profiles.create(name)` |
| Shortcuts (dock / installed apps) | `shortcuts.list()`, `create({name, url, profile?, fullscreen?, icon?, themeColor?, standalone?, isolated?})`, `update(id, changes)`, `remove(id)`, `open(id)` |
| Inspect a site | `apps.inspect(url)` → `{name, shortName, startUrl, display, themeColor, icon, hasManifest}` |
| Panels (tabs) | `panels.list()`, `open({url, profile?, x?, y?, width?, height?, visible?})`, `navigate(id, url)`, `back/forward/reload/stop(id)`, `focus/hide/show/maximize/close(id)` |
| Layout | `panels.getLayout()` → `{revision, items}`; `panels.setLayout({revision: read + 1, items})` — list EVERY panel once; overlapping panels need different `z` |
| Connected apps | `grants.list()`, `grants.revoke(origin)` (master token only; an app cannot manage other apps) |
| Window | `window.setFullscreen(bool)`, `capabilities.get()` |
| Events (SSE) | `for await (const e of dp.events.subscribe()) …` — `panel.opened/changed`, `panel.navigated {url}`, `panel.title {title}`, `panel.newWindow {url}` (popups: open them as a tab yourself), `connect.requested` |

Errors reject with `{status, code}`: `unauthorized` (key revoked or used from another origin), `origin_not_allowed`
(browser page whose origin is not connected: call `connect()`), `invalid_url`, `profile_not_found`,
`layout_revision_conflict` (re-read the layout and retry), `unsupported_operation` (check `capabilities`).

## Raw HTTP (what the SDK does for you)

`POST /v1/connect` (no token; browser pages send their Origin, scripts send `{"name","kind":"local"}`) → `202 {requestId}`;
`GET /v1/connect/{requestId}` long-polls 25 s → `{status: "pending"|"allowed"|"denied", token?}` (the token comes back once).
Then send `Authorization: Bearer <token>`. A key works only from the origin it was issued to. `429 request_pending` means
one card is already open; `429 recently_denied` means the user denied this origin in the last 24 h.

## Rules of thumb

- Read `capabilities.get()` first; mobile and some desktops report panels/fullscreen/extensions unavailable.
- Native panels sit above the dashboard page: hide them (`setLayout` with `visible:false`) while your own popovers are open.
- Never log or persist the key outside the user's machine. In a script, keep it in a file only the user can read.
- Do not retry `connect()` after `denied`. Do not ask the user for a token: the master token is for local developer scripts only.
- Full reference: https://yogasw.github.io/DockPanda/ · machine-readable: https://yogasw.github.io/DockPanda/llms.txt · OpenAPI: `contracts/openapi.yaml`.
