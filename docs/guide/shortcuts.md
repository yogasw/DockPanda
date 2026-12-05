# Shortcuts & dock

A shortcut is a saved server or app: a name, a URL, a profile, and display preferences. Shortcuts are persisted, so they are still there after a restart.

## What a shortcut stores

| Field | Meaning |
|---|---|
| `id` | Stable UUID. |
| `name` | Display name, up to 128 characters. |
| `url` | Absolute HTTP or HTTPS URL. |
| `profileId` | The app's default profile: what it opens in when you do not pick another. Defaults to `default`. |
| `profileIds` | Every profile the app holds (the default included). See [Profiles of an app](#profiles-of-an-app). |
| `fullscreen` | Open fullscreen by default. |
| `iconId` | Optional custom icon reference chosen by the user. |
| `icon` | Optional site icon as a `data:` URL, shown on the start page. |
| `themeColor` | Optional `#rgb` or `#rrggbb` color of the site. |
| `standalone` | Marks an [installed app](./install-a-site-as-an-app). |
| `showAddressBar` | Show the address bar for this app in the built-in launcher. Default `false`: an app opens without one. |

## The launcher is built around apps

The built-in launcher keeps your apps in a slim **rail** on the left (a bottom bar in narrow windows). Each app shows its real icon, a bar marks the app you are in, and **Home** at the top of the rail is the start page: a grid of your apps and an "Open a website" field.

Clicking an app focuses it. Its page is never opened twice: the same panel comes back to the front.

The header shows the app you are in, its **profile**, back and reload, and the **⋮ menu**. An app has no address bar by default. The address field appears only when you browse to a website, or when **Show address bar** is on for that app.

### Profiles of an app

Like a browser, each app holds its own profiles. Click the person button on an app's card (or **Profiles of this app…** in the ⋮ menu while you are in it) to choose which profile to open it with: the app opens in a window of its own for that profile, and the same app in another profile stays open next to it. Nothing is reloaded or switched behind your back, and the app's default profile does not change when you open it with another.

**Profiles of this app…** also adds a profile to the app, makes one the default, or removes one (the profile's sign-ins stay; an app keeps at least one). Apps can also get a profile of their own from code (`isolated: true`, below), and [the API](../reference/api#app-profiles) does the same.

The **Profile** row in the ⋮ menu is the main window's profile, used for websites you open by address. It never changes an app.

### The ⋮ menu

The menu opens over the app without leaving it:

| Item | What it does |
|---|---|
| Home | Shows the start page. The app keeps running. |
| Add server | Opens the Add server dialog. |
| Profiles | Lists profiles and creates a new one. |
| Show address bar | Per app, remembered. Only shown inside an app. |
| Create desktop shortcut | Only shown inside an app, on desktop. See [Desktop shortcuts](#desktop-shortcuts). |
| Local API, Updates, Fullscreen | Settings. |
| Use system title bar | Windows only, under **Window**. Off by default: DockPanda draws its own title bar in the header. On brings back the system one the next time DockPanda starts. |
| About | Version, platform, updates, reinstall and links. See [Updates](./updates). |

### Title bar and hidden bars

On Windows the window has no system frame: the header is the title bar, with the app icon and name, back, forward and reload, the three-dot menu, and the minimize, maximize and close buttons. Drag an empty part of the header to move the window and double-click it to maximize or restore; the window keeps its edges for resizing, snapping by dragging to a screen edge and its shadow. Linux and macOS keep their native title bar.

An app's manifest can hide the header, the rail, the window buttons and the panel icons ([`display`](../reference/manifest#display)). Hidden parts come back together with the header when the pointer rests on the edge, and always with the keyboard:

| Key | What it does |
|---|---|
| F11 | Shows every hidden part and keeps it shown; press again to hide them again. Plain fullscreen when nothing is hidden. |
| Alt+F | Opens the three-dot menu, even when its button is hidden. |

The first time something is hidden, DockPanda says "Press F11 to show the bars". Keys reach the shell while it has the focus: after clicking into a page, click the thin edge strip first.

While the menu or the profile list is open, the page stays visible and makes room beside the popover (in a very narrow window it hides instead). A dialog hides the page until you close it. The keyboard works too: arrow keys move, Esc closes. The menu has a single **Profile** row that shows the main window's profile (for websites opened by address) and opens the list. The list ends with **Manage profiles…**, which opens the profile manager.

## Add a server

The built-in launcher reads the site when you leave the address field or press Enter, and offers its icon and name. See [Install a site as an app](./install-a-site-as-an-app).

1. Enter the URL and a name.
2. Pick a profile, or turn on **Separate profile**.
3. **Create desktop shortcut** is on by default. **Show address bar** is off by default.
4. Save the shortcut. Open it. Opening an already-open shortcut focuses its panel rather than creating a second one.

## Desktop shortcuts

**Create desktop shortcut** writes an OS shortcut that starts DockPanda straight into the app, using `dockpanda://open?shortcut=<id>` (see [Deep links](./deep-links)). Because the link carries the app's id, renaming the app or changing its address never breaks the shortcut.

| System | What is written |
|---|---|
| Windows | A `.url` Internet Shortcut on the Desktop that uses the DockPanda icon. |
| Linux | A `.desktop` file in `~/.local/share/applications`, and a copy on `~/Desktop` when that folder exists. It uses the app's icon when it is a png or svg, else DockPanda's. Some desktops ask you to allow launching a file from the Desktop the first time. |
| macOS | A `.webloc` file on the Desktop. |
| Android and iOS | Not available. |

From code, use the deep link directly; there is no API call that writes OS files.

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

A shortcut created with `dashboard: true` opens its page with the [dashboard bridge](./build-a-browser#the-dashboard-bridge), so a connected dashboard can control DockPanda without a copied token.

## The dock

The dock sits outside the web content so icons stay reachable while another panel is active. You can pin several shortcuts, including two entries for the same service in different profiles. A custom shell or dashboard can draw its own dock from `GET /v1/shortcuts`.

The included [`add-server-dashboard`](https://github.com/yogasw/DockPanda/tree/develop/examples/add-server-dashboard) example is a small dock with an Add Server form built on the SDK.

## Manage shortcuts

`GET /v1/shortcuts`, `POST /v1/shortcuts`, `PATCH /v1/shortcuts/{id}`, `DELETE /v1/shortcuts/{id}` and `POST /v1/shortcuts/{id}/open`. See [Local API → Shortcuts](../reference/api#shortcuts).
