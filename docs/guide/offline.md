# Offline and unreachable servers

DockPanda tells you plainly when an app cannot be reached, instead of showing a blank or browser error page, and it recovers by itself.

## What you see

Before an app opens, DockPanda checks that its server answers (any HTTP answer counts, even an error status).

- **Connecting…** the device has a network but the server is not answering (VPN down, server restarting). The hint says *Check your VPN connection or the server.*
- **You are offline** the device has no network. DockPanda reconnects when the network is back.

Both screens keep **Retry**, try again on their own (after 2, 4, 8, 16 and then every 30 seconds) and retry at once when the operating system reports the network is back. The app opens as soon as the server answers.

## For pages and Office

```js
const dockpanda = await DockPanda.connect();
const { state, online, hint } = await dockpanda.network.get(); // "online" | "connecting" | "offline"
const stop = dockpanda.network.onChange(({ state }) => console.log(state));
```

`DockPanda.online` is the device's own state (`navigator.onLine`). The `network.changed` event carries the same object as `network.get()`.

## Service workers and the host cache

A page can be a PWA with its own service worker. Whether that works inside DockPanda depends on the platform webview, which DockPanda cannot change:

| Platform | Service workers in a DockPanda page |
|---|---|
| Windows (WebView2) | Supported; kept in the profile's data folder. |
| Android (WebView) | Supported. |
| macOS and iOS (WKWebView) | Only for app-bound domains, so not for arbitrary sites. |
| Linux (WebKitGTK) | Depends on the installed WebKitGTK version. |

This table comes from the platform documentation. It has not been verified inside DockPanda on each platform.

Because a page's own worker cannot be relied on, DockPanda has rules for its own small per-profile cache: the app's start page and same-origin static files only (HTML, CSS, scripts, images, fonts; never API answers), at most 4 MB per file, 32 MB and 400 files per profile, least recently used files removed first, and a clear action that forgets everything one profile cached. The rules and the on-disk store are implemented and unit tested (`dockpanda-core::offline`).

::: warning Not wired yet
The host does not fill or serve this cache yet, so an app whose server is unreachable shows **Connecting…** rather than a cached copy of its page. The per-app on/off setting and the "clear cache" menu action come with that wiring.
:::
