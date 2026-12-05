---
name: dockpanda
description: Use when code must open, arrange or watch web pages in DockPanda — the desktop launcher with profiles, panels and an in-app SDK (no server, no tokens) — e.g. "open this URL in DockPanda", "build a dashboard with tabs on DockPanda", "add a server/app to the dock", "listen for new windows", or when writing against @dockpanda/sdk or http://127.0.0.1:19340/v1.
---

# DockPanda

DockPanda has no server and no tokens. A page opened **inside DockPanda** gets `window.dockpanda`; the SDK calls it directly.
Never ask the user for a token or an endpoint: there are none. The only link from outside is one-way:
`dockpanda://open?url=<encoded>&profile=<name>`.

## SDK (no npm account needed)

```sh
# from the GitHub release (replace the version)
npm install https://github.com/yogasw/DockPanda/releases/download/v0.3.0/dockpanda-sdk-0.3.0.tgz
```

```js
import { DockPanda } from "@dockpanda/sdk";

if (DockPanda.available) {                 // false in an ordinary browser and in Node
  const dp = await DockPanda.connect();    // no options; rejects with code "unavailable" outside DockPanda
  await dp.panels.open({ url: "https://example.com", profile: "work" });
}
```

Every site is allowed by default. The user can block a site or reset it in **Site permissions** (shell menu).
Sensitive calls (`installedApps.list`, `installedApps.launch`) ask the user once per site with an Allow / Deny card.

## Functions

| Area | Calls |
|---|---|
| Windows and profiles | `open({url, profile?})`, `profiles.list()`, `profiles.create(name)` |
| Shortcuts | `shortcuts.list/create/update/remove/open(id, {profile?})/addProfile/removeProfile/createFromTemplate/createDesktopShortcut` |
| Panels | `panels.list/open/navigate/back/forward/reload/stop/focus/hide/show/maximize/close/getLayout/setLayout` |
| Window | `window.get/minimize/maximize/unmaximize/restore/hide/show/focus/close/quit/setAlwaysOnTop/setSize/setPosition/setFullscreen` |
| Manifest and theme | `manifest.get/set/patch/validate/schema`, `templates.list()`, `theme.get/set/reset`, `settings.get/set` |
| Installed OS apps | `installedApps.list()` → `{apps: [{id, name, kind, icon?}]}`, `installedApps.launch(id)` (asks once) |
| Running apps (Windows) | `apps.list()`, `apps.inspect(url)`, `windows.listNative(appId)` |
| Events | `for await (const e of dp.events.subscribe({signal})) …` (long-polls) |

## Errors

`error.code`: `unavailable` (not inside DockPanda), `origin_blocked`, `permission_denied`, `permission_timeout`,
`origin_unsupported`, `unknown_operation`, `invalid_arguments`, plus each operation's own (`profile_not_found`,
`shortcut_not_found`, `invalid_manifest` with `details`, `unsupported_capability`, ...).
Do not retry after `permission_denied` or `origin_blocked`: tell the user where to change it (Site permissions).
