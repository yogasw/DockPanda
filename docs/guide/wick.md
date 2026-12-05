# Use with wick

[wick](https://github.com/yogasw/wick) is a self-hosted AI agent workspace that runs in the browser. DockPanda is its desktop launcher: wick gets its own profile and a fullscreen window, and can open chats and links as DockPanda panels instead of browser tabs.

```text
DockPanda window (fullscreen, profile "wick")
├─ wick UI                      https://wick.example.com
└─ panels opened by wick  ──▶  chats, tickets, links
        ▲
        └── dockpanda.panels.open(...)   (the SDK inside the page, allowed by you)
```

## Two ways to connect

| Path | Setup | Use it when |
|---|---|---|
| [Deep link](./deep-links) `dockpanda://open?url=…` | None. No key, no card. | wick only needs to open a link or chat in DockPanda. **Start here.** |
| SDK with [`DockPanda.connect()`](../reference/sdk) | One **Allow** click | wick needs panels, layout, shortcuts or events. |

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

## 2. Let wick use DockPanda <Badge type="tip" text="new" />

There is nothing to connect: a page DockPanda opened already has the SDK. The first time wick's page uses it, DockPanda shows one card: **wick.example.com wants to use DockPanda**, with **Allow** and **Don't allow**. Click **Allow** once; it covers every function and is remembered for that origin.

In wick's page:

```js
import { DockPanda } from "https://cdn.jsdelivr.net/gh/yogasw/DockPanda@v0.3.0/sdk/src/index.js";

if (DockPanda.available) {
  const dockpanda = await DockPanda.connect();
}
```

See [Permissions for pages](./connect-a-site) for changing the decision later.

## 3. Open chats as panels

Once allowed, wick opens a chat or link as a panel:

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

## Changing your mind

Open the **⋯** menu while wick is open and use **This site: Allowed / Blocked**. The decision is per origin: `https://wick.example.com` does not cover `https://other.example.com`. Pages you open in a panel are ordinary remote pages; only the page that DockPanda opened as the app has the SDK, and only its top frame.

## Troubleshooting

| Symptom | Likely cause |
|---|---|
| `DockPanda.available` is `false` | The page is open in an ordinary browser, not in DockPanda. |
| `permission_denied` | You chose Don't allow, or blocked the site. Use **This site** in the ⋯ menu. |
| `permission_timeout` | Nobody answered the card in three minutes. Call again. |
| `profile_not_found` (404) | The profile name does not exist. Create it first. |
