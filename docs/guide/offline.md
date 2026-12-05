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

Because a page's own worker cannot be relied on, DockPanda keeps its own small per-profile **offline copy** of each app.

### What is kept

While an app's page loads from the network, the page tells the host which static files it loaded (only their addresses). The host then fetches them itself, with the page's own cookies, and keeps the app's start page and same-origin static files: HTML, CSS, scripts, images and fonts. Never API answers, never redirects (a redirect is usually a login page), never a response with `Cache-Control: no-store`, at most 4 MB per file, 32 MB and 400 files per profile (least recently used files go first). A page is refetched at most every ten minutes. Each profile has its own copy.

### What happens when the server does not answer

DockPanda opens the app from its copy instead of showing **Connecting…** full screen. The header shows an **Offline copy · Connecting…** badge, DockPanda keeps probing the server (after 2, 4, 8, 16 and then every 30 seconds, and at once when you click the badge or the system reports the network is back) and swaps the live page in as soon as the server answers.

An app opens from its copy only when it keeps one and its start page is cached. Otherwise you see **Connecting…** as before.

### Turning it off and clearing it

- Set `window.offlineCache` to `false` in the app's manifest (**Edit manifest**, or the Add server form). It is on by default for apps and shortcuts; a website opened by address keeps no copy. Reopen the app after changing it.
- **Clear offline cache** in the ⋯ menu forgets everything the app's profile cached.

### Limits of the copy

- **It is a snapshot, not the app running offline.** No webview lets a host answer requests for an arbitrary `https` address, so the copy is served from a private address (`dpcache`), a different origin than the app. The page's cookies, local storage and sign-in are not there, and calls to the server fail. You see how the app looked when it was last online.
- Files referenced by an absolute address of the app (`https://app.example.com/x.js`) instead of a path are not served from the copy; pages that use paths (`/x.js`, `x.js`) are.
- `window.dockpanda` calls from a copy answer with an `offline_copy` error until the live page is back.
- A page that loads files only after a user action is cached only for files it had loaded three seconds after the page finished loading.
- Desktop only. On Android and iOS the app still shows **Connecting…** while its server is down.
