# Use with wick

[wick](https://github.com/yogasw/wick) is a self-hosted AI agent workspace that runs in the browser. DockPanda is its desktop launcher: wick gets its own profile and a fullscreen window, and can open chats and links as DockPanda panels instead of browser tabs.

```text
DockPanda window (fullscreen, profile "wick")
├─ wick UI                      https://wick.example.com
└─ panels opened by wick  ──▶  chats, tickets, links
        ▲
        └── POST http://127.0.0.1:19340/v1/panels   (token + paired origin)
```

## Two ways to connect

| Path | Setup | Use it when |
|---|---|---|
| [Deep link](./deep-links) `dockpanda://open?url=…` | None. No token, no pairing. | wick only needs to open a link or chat in DockPanda. **Start here.** |
| Local API + token (below) | Token and a paired origin | wick needs panels, layout, shortcuts or events. |

Deep links are registered by the installers on Windows, macOS and Linux, and as an intent on Android. Everything below is the full path.

## 1. Add your wick server as a shortcut

Create a dedicated profile so wick's cookies stay separate, then save the shortcut with fullscreen on:

```js
await client.profiles.create("wick");
const wick = await client.shortcuts.create({
  name: "wick",
  url: "https://wick.example.com",
  profile: "wick",
  fullscreen: true
});
await client.shortcuts.open(wick.id);
```

Or do the same from the shell: choose **Add server**, tap the **wick** preset, enter the URL, pick the `wick` profile, and tick **Fullscreen**. The preset also pairs the origin when you save (step 2), and you can unpair it later under **Local API → Paired websites**.

## 2. Pair the wick origin <Badge type="tip" text="new" />

Skip this step if you used the **wick** preset in the shell, because it pairs for you.

A web page may call the loopback API only if its origin is paired. Pair your wick URL once:

```sh
curl -X PUT http://127.0.0.1:19340/v1/origins \
  -H "Authorization: Bearer $DOCKPANDA_TOKEN" \
  -H "Content-Type: application/json" \
  -d '{"origins":["https://wick.example.com"]}'
```

See [Pair a website](./pair-a-website) for the full flow, including CORS and Private Network Access.

## 3. Open chats as panels

With the origin paired and the token configured, wick opens a chat or link as a panel:

```js
await fetch("http://127.0.0.1:19340/v1/panels", {
  method: "POST",
  headers: {
    Authorization: `Bearer ${token}`,
    "Content-Type": "application/json"
  },
  body: JSON.stringify({
    target: { type: "web", url: "https://wick.example.com/chats/abc123" },
    profile: "wick"
  })
});
```

Use `GET /v1/panels/layout` and `PATCH /v1/panels/layout` to arrange them side by side, and subscribe to [events](../reference/events) to learn when a panel is closed.

## Open wick links without the API <Badge type="tip" text="new" />

When you only need "open this in DockPanda", wick can use a [deep link](./deep-links) instead of the API. It needs no token and no paired origin, and the OS starts DockPanda if it is closed:

```js
const link = `dockpanda://open?url=${encodeURIComponent(chatUrl)}&profile=wick`;
window.location.href = link;
```

Use the API (above) when wick needs panels, layout or events. On a phone, DockPanda runs in single-page mode and opens the link by navigating its only webview. See [Android and iOS](./mobile).

## Token handling

The bearer token authorizes everything the API can do. Treat it like a password.

- Get it from **Settings → Local API** in DockPanda. **Rotate** it there to revoke every client at once; open event streams end when the token changes.
- Keep it in a trusted local process, such as an environment variable or your OS keychain. Do not commit it, log it, or put it in a query string.
- The page you open in a panel never receives the token or a shell bridge. wick must be given the token by you (for example in its local settings); a loopback address on a remote server points to that server itself, so only a browser running **on your machine** can reach DockPanda.
- Prefer pairing the exact origin you use. Pairing is per origin, not per domain: `https://wick.example.com` does not cover `https://other.example.com`.

## Troubleshooting

| Symptom | Likely cause |
|---|---|
| `403 origin_not_allowed` | The page's origin is not paired. `PUT /v1/origins`. |
| `401 unauthorized` | Missing or rotated token. Copy the current one from Local API settings. |
| Browser blocks the request before it is sent | Private Network Access preflight failed. Update to a DockPanda build that supports origin pairing. |
| `404 profile_not_found` | The profile name does not exist. Create it first. |
