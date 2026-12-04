# Install a site as an app

Any website can become an app in DockPanda: it gets its own icon and color on the start page, opens without an address bar, and can keep its own cookies and sign-ins. Nothing is installed on the site's side. DockPanda only reads what the site already publishes.

## In the launcher

1. Choose **Add server** and type the address, for example `mail.example.com`.
2. Press Enter, or move to the next field. DockPanda loads the page and shows what it found: the icon, the name, and whether the site is a web app (it has a Web App Manifest) or a plain website. The name field fills in for you, and you can still change it.
3. Choose how it opens:
   - **Open as app (no address bar)** is on by default when the site asks for `standalone`, `minimal-ui` or `fullscreen` display. The toolbar then shows the app's name and icon instead of the address bar, with back, forward and reload kept. Press **Ctrl+L**, or the globe button, to bring the address bar back for that session.
   - **Separate profile** creates a profile named `app-<name>` for this app only (`app-<name>-2` when the name is taken). Its cookies and sign-ins are not shared with any other site.
4. **Save** or **Save & open**.

If the site cannot be read (offline, blocked, too large), the dialog says so and you can still add it as a normal server.

On the start page the tile shows the real icon on the site's theme color. A small window symbol marks apps that open without the address bar.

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
  standalone: ["standalone", "minimal-ui", "fullscreen"].includes(found.display),
  isolated: true
});
```

The fetch is done by DockPanda, not by your page, so it works for sites that do not allow cross-origin requests. See [`POST /v1/apps/inspect`](../reference/api#post-v1-apps-inspect) for the exact limits and the icon rules.

## What `standalone` means

`standalone` is a stored preference. The built-in launcher honors it by hiding the address bar. A custom shell or dashboard that draws its own chrome reads `GET /v1/shortcuts` and decides for itself, for example by hiding its toolbar. The page's own window is not changed, and OS shortcuts that open an app in a window of its own are not part of this release.

## Limits

- Icons are stored in the shortcut as `data:` URLs: `png`, `svg`, `webp` or `ico`, at most 256 KB each (about 190 KB of image). Larger icons are skipped and the next candidate is tried.
- `theme_color` and `background_color` are kept only as `#rgb` or `#rrggbb`.
- Sites that need a sign-in before they show their manifest are read as plain websites.
- `isolated` creates a new profile every time it is used, even for a site you saved before.
