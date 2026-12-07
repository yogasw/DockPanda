# SDK

`@dockpanda/sdk` is a typed ESM client for pages that run **inside DockPanda**. There is no endpoint and no token: DockPanda injects `window.dockpanda`, and the SDK calls it.

```js
import { DockPanda } from "@dockpanda/sdk";

if (DockPanda.available) {
  const dockpanda = await DockPanda.connect();
  await dockpanda.panels.open({ url: "https://example.com" });
}
```

`DockPanda.available` is `false` in an ordinary browser and in Node, and `connect()` then rejects with `error.code === "unavailable"`. Every call can also reject with `permission_denied` or `permission_timeout`; see [Bridge operations](./api#permissions-and-errors).

## Install

The package is built in CI from `sdk/` and attached to every [GitHub Release](https://github.com/yogasw/DockPanda/releases) as `dockpanda-sdk-<version>.tgz`.

```sh
npm install ./dockpanda-sdk-0.1.0.tgz
```

## Methods

`connect()` returns a `DockPandaClient`. `new DockPandaClient({ bridge })` accepts any object with `call(operation, args)`, which is how tests stub it.

| Method | Operation |
|---|---|
| `capabilities.get()` | `capabilities.get` |
| `open(request)` | `windows.open` |
| `listProfiles()` / `profiles.list()`, `createProfile(name)` / `profiles.create(name)` | `profiles.*` |
| `shortcuts.list()`, `create(s)`, `update(id, s)`, `remove(id)` | `shortcuts.*` |
| `shortcuts.open(id, { url?, profile? })`, `addProfile(id, { name } or { profile })`, `removeProfile(id, profileId)` | per-app profiles |
| `shortcuts.createFromTemplate(templateId, overrides?)`, `createDesktopShortcut(id)` | |
| `settings.get()`, `settings.set(partial)` | desktop only |
| `manifest.get(id)`, `set(id, m)`, `patch(id, p)`, `validate(m)`, `schema()` | `manifest.*` |
| `templates.list()` | |
| `theme.get()`, `set(theme)`, `reset()` | |
| `apps.list()`, `apps.inspect(url)`, `windows.listNative(appId)` | running apps (Windows) |
| `installedApps.list()`, `installedApps.launch(id)` | sensitive: asks the user once |
| `openPanel(req)`, `panels.list()`, `open({ url \| nativeWindow, profile?, x?, y?, width?, height?, visible?, chrome? })` | `chrome` gives a page panel a [header](../guide/panels#panel-header-chrome) |
| `panels.navigate/back/forward/reload/stop/focus/hide/show/maximize/freeze/unfreeze/close(id, ...)`, `getLayout()`, `setLayout(l)` | |
| `panels.beginGesture()`, `panels.endGesture()` | Swap placed panels for placeholders while a canvas is panned or zoomed; both answer `{ active, timeoutMs }`. See [canvas gestures](../guide/panels#canvas-gestures) |
| `window.get()`, `minimize()`, `maximize()`, `unmaximize()`, `restore()`, `hide()`, `show()`, `focus()`, `close()`, `quit()`, `setAlwaysOnTop(b)`, `setSize(w, h)`, `setPosition(x, y)`, `setFullscreen(b)` | desktop only |
| `notifications.*`, `audio.*` | reserved; reject with `unsupported_capability` |
| `events.subscribe({ signal?, lastEventId? })` | async iterable over `events.poll` |
| `network.get()`, `network.onChange(handler)` | `{ state: "online" \| "connecting" \| "offline", online, hint }` for the app's server; `onChange` returns a stop function. `DockPanda.online` is the device's own state. |

No longer available: `grants.*`, the `baseUrl`, `fetch` and credential options of the client, and the `name` and `scopes` options of `connect()`. Pages call `window.dockpanda` through `DockPanda.connect()` and are asked once.
