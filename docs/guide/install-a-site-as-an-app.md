# Install a site as an app

Any website can become an app in DockPanda: it gets its own icon and color on the start page, opens without an address bar by default, and can keep its own cookies and sign-ins. Nothing is installed on the site's side. DockPanda only reads what the site already publishes.

## In the launcher

1. Choose **Add server** and type the address, for example `mail.example.com`.
2. Press Enter, or move to the next field. DockPanda loads the page and shows what it found: the icon, the name, and whether the site is a web app (it has a Web App Manifest) or a plain website. The name field fills in for you, and you can still change it.
3. Choose how it opens:
   - **Separate profile** creates a profile named `app-<name>` for this app only (`app-<name>-2` when the name is taken). Its cookies and sign-ins are not shared with any other site.
   - **Create desktop shortcut** (on by default) adds an icon to your desktop that opens straight into the app. See [Desktop shortcuts](./shortcuts#desktop-shortcuts).
   - **Show address bar** (off by default). An app opens like an app, with its name, icon and profile in the header and no address field. Turn it on here, or later from the ⋮ menu inside the app. **Ctrl+L** shows it too. The choice is remembered per app.
4. **Save** or **Save & open**.

If the site cannot be read (offline, blocked, too large), the dialog says so and you can still add it as a normal server.

The app appears in the rail on the left and on the start page with its real icon on the site's theme color.

## From code

Ask DockPanda to read the site, then save it with what it returned:

```js
const found = await client.apps.inspect("https://mail.example.com");
// { name, shortName, startUrl, display, themeColor, backgroundColor, icon, hasManifest, … }

await client.shortcuts.create({
  name: found.shortName ?? found.name,
  url: found.startUrl,
  icon: found.icon ?? undefined,
  themeColor: found.themeColor ?? undefined,
  standalone: true,
  showAddressBar: false,
  isolated: true
});
```

The fetch is done by DockPanda, not by your page, so it works for sites that do not allow cross-origin requests. See [`POST /v1/apps/inspect`](../reference/api#post-v1-apps-inspect) for the exact limits and the icon rules.

## What `standalone` and `showAddressBar` mean

Both are stored preferences. `standalone` marks the shortcut as an installed app (use the manifest's `display` as a hint). In the built-in launcher every saved app opens without an address bar, and `showAddressBar` turns it on for that app. A custom shell or dashboard that draws its own chrome reads `GET /v1/shortcuts` and decides for itself. The page's own window is not changed: apps open inside DockPanda, and the OS shortcut starts DockPanda on that app.

An app can also get its own profile from code: send `isolated: true` when creating it, or `{ "isolated": true }` in a `PATCH` to move an existing app to a new profile named `app-<name>`. `{ "profile": "work" }` moves it to an existing one. Open the shortcut again to apply it to the panel.

## Limits

- Icons are stored in the shortcut as `data:` URLs: `png`, `svg`, `webp` or `ico`, at most 256 KB each (about 190 KB of image). Larger icons are skipped and the next candidate is tried.
- `theme_color` and `background_color` are kept only as `#rgb` or `#rrggbb`.
- Sites that need a sign-in before they show their manifest are read as plain websites.
- `isolated` creates a new profile every time it is used, even for a site you saved before.
