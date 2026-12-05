# Connect a site or app <Badge type="tip" text="new" />

No token to copy. A site or app asks to connect, DockPanda shows a card with **Allow** and **Deny**, and the app gets its own key once you click Allow. The [SDK](../reference/sdk) does all of it in one call:

```js
import { DockPanda } from "@dockpanda/sdk";

const dockpanda = await DockPanda.connect({ name: "My dashboard" });
await dockpanda.panels.open({ url: "https://example.com" });
```

## What you see

1. The app calls `DockPanda.connect({ name })`.
2. DockPanda comes to the front and shows a card: the app name, the website it runs on, what it will be able to do (open pages, manage panels, create and change shortcuts), and the buttons **Allow** and **Deny**. The page you were looking at is hidden while the card is open.
3. **Allow** gives the app a key of its own and the call returns a ready client. **Deny** makes the call reject with `denied`.

The app is remembered. Next time `connect()` finds its saved key, checks it still works and returns at once, with no card.

## Connected apps

Open **Connected apps** in the shell menu to see everything you allowed, when each app last used its key, and a **Disconnect** button. Disconnecting stops that app's key at once and ends its open event streams. The app can ask again, and you decide again.

A website that was paired in an older version appears here as *asks again next time*: it keeps working as an allowed origin, but has no key until it calls `connect()` once.

## What Allow means

- The key belongs to **one origin**. A key used from any other origin is refused, even by a site you also connected. Keep it in that site's own storage.
- A local script (no browser) is identified by the name it gives and may only use its key without an `Origin` header.
- DockPanda stores only a hash of each key. Nobody, including you, can read a key back from the state file.
- An allowed app can open pages and manage panels and shortcuts. Starting programs installed on this computer is a separate permission an app must ask for (`scopes: ["apps.launch"]`); the card lists it when asked. See [Launch installed apps](./launch-installed-apps). It never gets other profiles' data, and it cannot connect other apps or read the master token.

## Rules for asking

- **One question at a time.** While a card is waiting, other requests get `429 request_pending` (the SDK rejects with `busy`).
- **Deny sticks for 24 hours.** An origin you denied cannot ask again for a day (`429 recently_denied`, with a `Retry-After` header; the SDK rejects with `denied`). Restarting DockPanda clears this.
- **Unanswered cards expire** after three minutes and count as denied, without the 24 hour wait.
- Requests are made only from a real browser origin, or by a local script that says `{"kind": "local"}`.

## The HTTP flow behind the SDK

You do not need this unless you are not using the SDK. See the [API reference](../reference/api#connect) for every field.

```sh
# 1. Ask. No token. From a browser the Origin header is added for you;
#    a local script says it is local.
curl -X POST http://127.0.0.1:19340/v1/connect \
  -H "Content-Type: application/json" \
  -d '{"name":"Backup script","kind":"local"}'
# 202 {"requestId":"3f0c…"}

# 2. Wait for the answer. Long-polls up to 25 seconds, so call it in a loop.
curl http://127.0.0.1:19340/v1/connect/3f0c…
# {"status":"pending"}
# {"status":"allowed","token":"dpg_…"}   (the token comes back exactly once)
# {"status":"denied"}

# 3. Use the key like any bearer token.
curl -H "Authorization: Bearer dpg_…" http://127.0.0.1:19340/v1/capabilities
```

Browsers may call `/v1/connect` from any origin (that is how a site asks). Every other endpoint answers `403 origin_not_allowed` to a browser page whose origin is not connected, and answers the preflight `OPTIONS` request, including Private Network Access, for connected origins.

## Dashboards opened by DockPanda

A page that DockPanda itself opens as a dashboard (a shortcut with `dashboard: true`) whose origin is connected receives `window.__DOCKPANDA__` automatically, so `DockPanda.connect()` returns at once without a card. See [the dashboard bridge](./build-a-browser#the-dashboard-bridge).

## Security notes

- Allow only sites you trust with your launcher. A connected page can open pages and read your shortcuts.
- Disconnect an app in **Connected apps**, or replace the master token under **Advanced (for developers)** to cut off scripts that use it. Replacing the master token does not touch app keys.
- A local program can always send a request that claims any name, so read the card: a request from a browser shows the website's origin, a request from a script says *A program on this computer*.
