# Use with wick

[wick](https://github.com/yogasw/wick) is a self-hosted AI agent workspace that runs in the browser. DockPanda is its desktop launcher: wick gets its own profile and a fullscreen window, and can open chats and links as DockPanda panels instead of browser tabs.

```text
DockPanda window (fullscreen, profile "wick")
├─ wick UI                      https://wick.example.com
└─ panels opened by wick  ──▶  chats, tickets, links
        ▲
        └── POST http://127.0.0.1:19340/v1/panels   (its own key, granted by you)
```

## Two ways to connect

| Path | Setup | Use it when |
|---|---|---|
| [Deep link](./deep-links) `dockpanda://open?url=…` | None. No key, no card. | wick only needs to open a link or chat in DockPanda. **Start here.** |
| Local API with [`DockPanda.connect()`](../reference/sdk#dockpanda-connect-options) | One **Allow** click | wick needs panels, layout, shortcuts or events. |

Deep links are registered by the installers on Windows, macOS and Linux, and as an intent on Android. Everything below is the full path.

## 1. Add your wick server as a shortcut

Create a dedicated profile so wick's cookies stay separate, then save the shortcut with fullscreen on:

```js
await dockpanda.profiles.create("wick");
const wick = await dockpanda.shortcuts.create({
  name: "wick",
  url: "https://wick.example.com",
  profile: "wick",
  fullscreen: true
});
await dockpanda.shortcuts.open(wick.id);
```

Or do the same from the shell: choose **Add server**, tap the **wick** preset, enter the URL, pick the `wick` profile, and tick **Fullscreen**.

## 2. Let wick connect <Badge type="tip" text="new" />

The first time wick's page asks to use DockPanda, DockPanda shows a card: **wick wants to connect**, with the origin `https://wick.example.com`, and **Allow** or **Deny**. Click **Allow** once. wick keeps its own key in its page storage and uses it from then on. There is nothing to copy.

In wick's page, one call does it:

```js
import { DockPanda } from "https://cdn.jsdelivr.net/gh/yogasw/DockPanda@v0.3.0/sdk/src/index.js";

const dockpanda = await DockPanda.connect({ name: "wick" });
```

If wick runs inside DockPanda as a [dashboard](./build-a-browser#the-dashboard-bridge) shortcut and its origin is already connected, the call returns at once with no card. See [Connect a site or app](./connect-a-site) for the full flow and the rules (one card at a time, a denial lasts 24 hours).

## 3. Open chats as panels

With wick connected, it opens a chat or link as a panel:

```js
await dockpanda.panels.open({
  url: "https://wick.example.com/chats/abc123",
  profile: "wick"
});
```

Use `panels.getLayout()` and `panels.setLayout()` to arrange them side by side, and subscribe to [events](../reference/events) to learn when a panel is closed.

## Open wick links without the API <Badge type="tip" text="new" />

When you only need "open this in DockPanda", wick can use a [deep link](./deep-links) instead of the API. It needs no key and no card, and the OS starts DockPanda if it is closed:

```js
const link = `dockpanda://open?url=${encodeURIComponent(chatUrl)}&profile=wick`;
window.location.href = link;
```

Use the SDK (above) when wick needs panels, layout or events. On a phone, DockPanda runs in single-page mode and opens the link by navigating its only webview. See [Android and iOS](./mobile).

## Keys and revoking

wick's key is stored only in wick's own page storage and works only from `https://wick.example.com`.

- Open **Connected apps** in DockPanda to see when wick last used its key. **Disconnect** stops it at once; wick can ask again and you decide again.
- The page you open in a panel never receives a key or a shell bridge. A loopback address on a remote server points to that server itself, so only a browser running **on your machine** can reach DockPanda.
- Connecting is per origin, not per domain: `https://wick.example.com` does not cover `https://other.example.com`.

## Troubleshooting

| Symptom | Likely cause |
|---|---|
| `connect()` rejects with `denied` | You clicked Deny, or denied this site in the last 24 hours. Restarting DockPanda clears the wait. |
| `connect()` rejects with `busy` | Another app has a card open. Answer it, then retry. |
| `connect()` rejects with `unavailable` | DockPanda is not running on this machine. |
| `403 origin_not_allowed` | The page's origin is not connected. Call `DockPanda.connect()` from that page. |
| `401 unauthorized` | The key was disconnected or used from another origin. `connect()` forgets it and asks again. |
| `404 profile_not_found` | The profile name does not exist. Create it first. |
