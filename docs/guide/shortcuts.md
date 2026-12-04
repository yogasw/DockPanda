# Shortcuts & dock

A shortcut is a saved server or app: a name, a URL, a profile, and display preferences. Shortcuts are persisted, so they are still there after a restart.

## What a shortcut stores

| Field | Meaning |
|---|---|
| `id` | Stable UUID. |
| `name` | Display name, up to 128 characters. |
| `url` | Absolute HTTP or HTTPS URL. |
| `profileId` | The profile the shortcut opens in. Defaults to `default`. |
| `fullscreen` | Open fullscreen by default. |
| `iconId` | Optional custom icon reference chosen by the user. |
| `icon` | Optional site icon as a `data:` URL, shown on the start page. |
| `themeColor` | Optional `#rgb` or `#rrggbb` color of the site. |
| `standalone` | Open as an [installed app](./install-a-site-as-an-app), without the address bar. |

## Add a server

The built-in launcher reads the site when you leave the address field or press Enter, and offers its icon, name and an "Open as app" choice. See [Install a site as an app](./install-a-site-as-an-app).

1. Enter the URL and a name.
2. Save the shortcut. It uses the active profile unless you pick another.
3. Open it. Opening an already-open shortcut focuses its panel rather than creating a second one.

From code:

```js
const shortcut = await client.shortcuts.create({
  name: "Office",
  url: "https://office.example.com",
  fullscreen: true
});
await client.shortcuts.open(shortcut.id);
```

`shortcuts.open(id, { url })` can override the target URL for a single open, for example to deep-link into a chat.

A shortcut created with `dashboard: true` opens its page with the [dashboard bridge](./build-a-browser#the-dashboard-bridge), so a paired dashboard can control DockPanda without a copied token.

## The dock

The dock sits outside the web content so icons stay reachable while another panel is active. You can pin several shortcuts, including two entries for the same service in different profiles. A custom shell or dashboard can draw its own dock from `GET /v1/shortcuts`.

The included [`add-server-dashboard`](https://github.com/yogasw/DockPanda/tree/develop/examples/add-server-dashboard) example is a small dock with an Add Server form built on the SDK.

## Manage shortcuts

`GET /v1/shortcuts`, `POST /v1/shortcuts`, `PATCH /v1/shortcuts/{id}`, `DELETE /v1/shortcuts/{id}` and `POST /v1/shortcuts/{id}/open`. See [Local API → Shortcuts](../reference/api#shortcuts).
