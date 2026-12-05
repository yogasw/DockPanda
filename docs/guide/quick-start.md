# Quick start

## 1. Type a URL

When DockPanda opens you land on a **start page** that lists your saved shortcuts, with the cursor already in the address bar. Type or paste a URL and press **Enter**. The page opens in the `default` profile. The toolbar gives you back, forward, reload, the current address and a profile picker. No account or setup is needed.

## 2. Create a profile

Open the profile picker and create a profile such as `work` or `personal`. Open the same site in both and sign in with a different account in each. Logins persist across restarts as long as the site keeps the session valid. See [Profiles](./profiles).

## 3. Save a shortcut

Use **Add server** on the start page (or **Save as shortcut** after opening a site). The dialog has a **wick** preset: it fills in a name and a `https://wick.example.com` placeholder, and the page asks your permission the first time it uses DockPanda (see [Use with wick](./wick)). The name is pre-filled and editable; the icon and fullscreen preference are optional. The shortcut stays in the dock and survives a restart. See [Shortcuts & dock](./shortcuts).

## 4. Go fullscreen

Tick **Fullscreen** on a shortcut to open it with the launcher chrome kept to a minimum. There is always a local way to leave fullscreen, so you cannot lock yourself in. Apps can also toggle it with `PUT /v1/window/fullscreen`.

## 5. Use panels

Each opened page is a **panel** inside the main window. Panels can be moved, resized, hidden, maximized and closed. A second click on the same shortcut focuses the existing panel instead of opening a duplicate. See [Panels & layout](./panels).

## 6. Call it from a page

A page opened inside DockPanda can use the SDK with no setup:

```js
import { DockPanda } from "@dockpanda/sdk";

const dockpanda = await DockPanda.connect();
const { windowId } = await dockpanda.open({ url: "https://example.com", profile: "work" });
```

Outside DockPanda the SDK reports `DockPanda.available === false`; the one-way `dockpanda://open?url=...&profile=...` link still opens a page.

Continue with the [bridge reference](../reference/api) or the [SDK](../reference/sdk).
