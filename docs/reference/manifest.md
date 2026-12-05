# App manifest

Every per-server setting lives in one declarative document, the **app manifest** (`dockpanda.manifest/v1`), modelled on Slack's app manifest. You can write it by hand, have an AI generate it, edit it from a web app through the [SDK](./sdk), or start from a [template](#templates). The JSON Schema, [`contracts/manifest.schema.json`](https://github.com/yogasw/DockPanda/blob/develop/contracts/manifest.schema.json), is the **single source**: see [The schema is the source](#the-schema-is-the-source).

The manifest is stored on the shortcut and is the source of truth. The classic shortcut fields (`name`, `url`, `icon`, `themeColor`, `standalone`, `showAddressBar`, `fullscreen`, `dashboard`, `iconId` and the profile) mirror it one to one, so existing clients and the `/v1/shortcuts` calls keep working: change a classic field and the manifest follows, change the manifest and the classic fields follow. Saved servers get their manifest the first time DockPanda reads its state. Nothing is lost.

```json
{
  "schema": "dockpanda.manifest/v1",
  "name": "Team board",
  "url": "https://board.example.com",
  "description": "Kanban for the team",
  "themeColor": "#2f5fe3",
  "isolated": true,
  "display": { "standalone": true, "autoHideSidebar": true },
  "shortcuts": [
    { "key": "Ctrl+R", "action": "reload" },
    { "key": "Alt+1", "action": "navigate:/boards/1" }
  ],
  "theme": { "mode": "dark", "tokens": { "--accent": "#ff6600" } },
  "permissions": ["theme"],
  "extensions": { "owner": "ops" }
}
```

Only `name` and `url` are required. Defaults are listed below.

## Fields

| Field | Type | Default | Meaning |
|---|---|---|---|
| `schema` | `"dockpanda.manifest/v1"` | | Optional marker. When present it must be exactly this value. |
| `name` | string, 1–128 characters, no control characters | required | Name in the rail and the header. |
| `url` | absolute `http`/`https` URL | required (unless `native`) | Start page. |
| `native` | `{ exePath, windowTitle? }` | | A desktop app to embed instead of a website (Windows). Excludes `url`, `profile`, `isolated` and `dashboard`. |
| `description` | string, up to 512 characters | none | Free text. |
| `icon` | `http(s)` URL (up to 2048 characters) or a base64 `data:` URL of a png, svg, webp or ico image (up to 256 KB) | none | The app icon. Only a `data:` icon is mirrored to the classic `icon` field. |
| `iconId` | string, up to 256 characters | none | Identifier of a built-in icon. |
| `themeColor` | `#rgb` or `#rrggbb` | none | Accent of the app. Stored lower-cased. |
| `profile` | string, up to 64 characters | the current profile, else `default` | Name of an existing profile. Unknown profiles are rejected with `404 profile_not_found`. |
| `isolated` | boolean | `false` | On write: create a profile of its own (`app-<name>`) and use it. Cannot be combined with `profile`. A stored manifest names the resulting profile in `profile` and drops `isolated`, so writing a manifest back never creates a second profile. |
| `dashboard` | boolean | `false` | Opens the page with the [dashboard bridge](../guide/build-a-browser#the-dashboard-bridge) when its origin is connected. |
| `display` | object | all `false` | See [display](#display). |
| `shortcuts` | array of `{ key, action }`, up to 32 | `[]` | See [shortcut keys](#shortcut-keys). |
| `window` | object | `{ "closeToTray": false }` | See [window](#window). |
| `theme` | object | none | Same shape and limits as [`PUT /v1/theme`](./theme): `mode`, `tokens`, `css`. Applied only while this app is focused; the shell goes back to the global theme when you leave the app. |
| `permissions` | array of strings, up to 32, unique, each `^[a-z][A-Za-z0-9._:-]{0,47}$` | `[]` | Reserved. Pages are allowed per origin with one Allow / Don't allow card, so this list has no effect. |
| `extensions` | object, up to 16 KB | none | Free-form settings for future features. Kept as it is. |

The manifest without its icon is limited to 64 KB.

### display

| Key | Default | Meaning |
|---|---|---|
| `standalone` | `false` | Opens the page as an installed app: no browser chrome where the host supports it. |
| `addressBar` | `false` | Shows the address bar for this app. |
| `fullscreen` | `false` | Opens the app in fullscreen. Press Esc to leave. |
| `autoHideSidebar` | `true` | Hides the app rail. Rest the pointer on the left edge (the bottom edge on narrow windows) to reveal it; it hides again shortly after the pointer leaves. |
| `autoHideHeader` | `true` | Hides the header. Move the pointer to the top edge to reveal it. Like Office's full mode. |
| `revealOnEdge` | `true` | Brings an auto-hidden rail or header back when the pointer rests on its edge (about 120 ms, within 16 px of the left edge or 24 px of the top edge, or on the thin strip). Off: only the keyboard brings it back. A revealed bar hides again about 600 ms after the pointer leaves it, never while a menu or dialog is open. |
| `hideWindowControls` | `true` | Hides the window buttons (minimize, maximize, close) of the custom title bar (Windows) until the header is revealed; fullscreen hides them as well. They come back together with the header: when the pointer reveals it (`revealOnEdge` on), or on a keyboard action (F11, Alt+F, a header shortcut). |
| `hidePanelIcons` | `true` | Hides the back, forward, reload and menu buttons until the header is revealed, the same way (also when the header itself stays visible: resting the pointer on it brings them back). With `revealOnEdge` off only the keyboard does. Phones keep them. |
| `startMinimized` | `false` | Declared for hosts that can start the app minimized. The built-in shell stores it but does not act on it yet. |

**Getting hidden bars back.** Nothing hidden can trap you. **F11** shows every hidden part (header, rail, window controls, panel icons) and keeps them until you press F11 again; when nothing can be hidden it toggles fullscreen. **Alt+F** opens the three-dot menu even when its button is hidden. The first time anything is hidden, DockPanda shows a one-time notice, "Press F11 to show the bars". The keys reach the shell while it has the focus: after clicking into a page, click the thin edge strip first. The shortcuts cannot be rebound or removed by a manifest.

The chrome keys (`autoHideSidebar`, `autoHideHeader`, `revealOnEdge`, `hideWindowControls`, `hidePanelIcons`) are on unless a manifest says otherwise. A manifest that spells a key out keeps that value; only a key it leaves out takes the default. The manifest DockPanda returns always lists every key, so an app saved before a key existed shows the key with its default. To keep the rail and header visible, set `autoHideSidebar` and `autoHideHeader` to `false`.

Unknown keys inside `display` are rejected, so a typo is reported instead of silently ignored.

### shortcut keys

Each entry binds a key chord to an action:

```json
{ "key": "Ctrl+Shift+R", "action": "reload" }
```

Keys are written as modifiers joined by `+` and one key: modifiers `Ctrl`, `Alt`, `Shift`, `Meta` and `Mod` (Ctrl, or Cmd on macOS), then a letter, a digit, `F1`–`F24`, one of ``[ ] , . / - = ; ' ` ``, or a named key (`Left`, `Right`, `Up`, `Down`, `Enter`, `Escape`, `Tab`, `Space`, `Home`, `End`, `PageUp`, `PageDown`, `Backspace`, `Delete`, `Insert`). A letter, digit or punctuation key needs at least one modifier. Keys are normalized to this spelling (`ctrl+shift+r` becomes `Ctrl+Shift+R`) and a key may be bound once.

| Action | Does |
|---|---|
| `reload` | Reloads the page. |
| `back`, `forward` | Navigates the page history. |
| `fullscreen` | Toggles fullscreen. |
| `toggleSidebar` | Shows or hides the app rail. |
| `toggleHeader` | Shows or hides the header. |
| `focusAddress` | Focuses the address bar (shows it first when hidden). |
| `openDevtools` | Opens developer tools where the host supports them; otherwise the shell shows a notice. |
| `navigate:<path>` | Opens a path on the app's own origin, such as `navigate:/inbox`. The path starts with a single `/`, has no spaces or backslashes and is at most 512 characters, so a shortcut can never leave the app's origin. |

An unknown action is rejected (`/shortcuts/0/action`).

The shell handles these keys while the shell has the keyboard focus, like `Ctrl+L` today. While the page itself has focus its own keyboard handling wins.

### window

| Key | Default | Meaning |
|---|---|---|
| `width`, `height` | none | Preferred window size, whole numbers from 200 to 10000. |
| `closeToTray` | `false` | Closing the window hides it to the tray. |
| `pinchZoom` | `true` | Page zoom works like a normal browser in the app's panel: a touchpad pinch, Ctrl+wheel, Ctrl+plus and Ctrl+minus zoom the page and Ctrl+0 resets it. Set it to `false` for a page that must never zoom. The desktop host applies it when the app's panel opens (Windows today); reopen the app after changing it. |
| `offlineCache` | `true` | Keep a small offline copy of the app's start page and same-origin static files (HTML, CSS, scripts, images, fonts; never API answers) so the app still opens while its server is unreachable. Applies to apps and shortcuts; a website opened by address keeps no copy. Reopen the app after changing it; **Clear offline cache** in the menu forgets the copy. See [Offline](../guide/offline.md). |

`width`, `height` and `closeToTray` are stored and returned for hosts that size a window per app. The built-in shell does not apply them yet; the global equivalents are under **Settings**.

When a page is zoomed, the menu shows **Reset zoom** (Ctrl+0) in the app's group; it puts the page back to 100 %. With `pinchZoom` off there is no page zoom to reset.

## Unknown keys

Unknown **top-level** keys are kept and returned as they were written, so a manifest written for a newer DockPanda survives a round trip through an older one. Unknown keys **inside** `display`, `window`, a shortcut entry, `native` or `theme` are errors. Put free-form data in `extensions`.

## Validation

Every problem is reported with a [JSON pointer](https://www.rfc-editor.org/rfc/rfc6901), and nothing is stored when there is one:

```json
{
  "error": {
    "code": "invalid_manifest",
    "message": "/shortcuts/0/action: unknown action; use one of reload, back, … or navigate:<path> (and 1 more)",
    "details": [
      { "pointer": "/shortcuts/0/action", "message": "unknown action; use one of reload, back, forward, fullscreen, toggleSidebar, toggleHeader, focusAddress, openDevtools or navigate:<path>" },
      { "pointer": "/window/width", "message": "must be a whole number from 200 to 10000" }
    ]
  }
}
```

Icons, theme colors, URLs and the `theme` object follow the same limits and sanitizing as the classic fields and the [theme API](./theme). Use `POST /v1/manifests/validate` for a dry run.

## API

Same permission as the other shortcut writes. See the [SDK](./sdk) for examples.

| Call | Does |
|---|---|
| `GET /v1/shortcuts/{id}/manifest` | The manifest, every default filled in. |
| `PUT /v1/shortcuts/{id}/manifest` | Replaces the whole manifest. Keys you leave out go back to their default. |
| `PATCH /v1/shortcuts/{id}/manifest` | [JSON merge patch](https://www.rfc-editor.org/rfc/rfc7396): objects merge, `null` removes a key, arrays replace. |
| `POST /v1/manifests/validate` | Dry run. `200` with `{ valid, errors, warnings, manifest? }`; `manifest` is the normalized form. Unknown top-level keys come back as warnings. |
| `POST /v1/shortcuts` with `{ "manifest": { … } }` | Creates a shortcut from a manifest. Send the manifest alone, not together with the classic fields. |
| `GET /v1/manifest/schema` | The JSON Schema itself, for web apps, the SDK (`manifest.schema()`) and AI tools. |
| `GET /v1/templates` | The built-in templates. |
| `POST /v1/shortcuts/from-template` | `{ templateId, overrides? }`: merges `overrides` into the template and creates the shortcut. |

Every successful write emits `shortcut.manifest.changed` with `{ shortcutId, manifest }` (see [Events](./events)). The `manifest` [capability](./capabilities) is `available`.

YAML is not accepted by the API; send JSON.

## Templates

A template is a partial manifest without a `url`. Pass the `url` (and anything else) as `overrides`.

| `id` | What it sets |
|---|---|
| `web-app` | A plain web app: standalone, `Ctrl+R` reloads. |
| `wick-workspace` | A wick server: own profile, dashboard bridge, `windows`, `panels` and `theme` permissions. |
| `kiosk` | Fullscreen with the rail and header hidden until the pointer touches the edge; `F11`, `Ctrl+Shift+H` and `Ctrl+Shift+B` toggle them. |
| `chat-app` | Own profile, closes to the tray, asks for `notifications`, `extensions.unreadBadge: true`. The rail shows an unread dot when the page reports new activity. |

## The schema is the source

New per-app settings go in the manifest schema, not in hand-built UI. Every field in [`contracts/manifest.schema.json`](https://github.com/yogasw/DockPanda/blob/develop/contracts/manifest.schema.json) carries what a generated UI needs:

| Keyword | Used for |
|---|---|
| `title`, `description` | The label and help text of the form field; the hint in the editor's key list and on hover. |
| `default` | The value a toggle shows when the key is absent. Every boolean has one. |
| `enum` | The options of a select, and the values the editor suggests. |
| `examples` | Values the editor suggests for free strings, such as shortcut actions. |
| `x-group` | The form section (`general`, `display`, `keys`, `window`, `look`, `advanced`; declared in `x-groups`). |
| `x-widget` | The control: `toggle`, `text`, `number`, `select`, `color`, `icon`, `list` (comma separated strings), `key-binding` (rows of key and action), `json` (a JSON editor) or `hidden`. Without a hint the widget follows the type. |

The shell serves this file through `GET /v1/manifest/schema` and renders from it at runtime, so adding a field to the schema adds it to the **Add server → Advanced: manifest** form and the **Edit manifest** dialog with no shell code. Keys the schema does not know are kept and shown in an **Other fields** JSON editor. The Rust parser still decides what is valid (`POST /v1/manifests/validate`); a test checks that the schema and the parser list the same top-level keys and that every field has a title, a description, a group and (for toggles) a default.

### Behaviour registry

What a setting *does* is wired separately, in a small registry in the shell keyed by field path (`shells/default/main.js`, `BEHAVIORS`). Today it wires `display.autoHideSidebar`, `display.autoHideHeader`, `display.revealOnEdge`, `display.hideWindowControls`, `display.hidePanelIcons` (`window.pinchZoom` is stored; the host applies it), `display.fullscreen`, `shortcuts` and `theme`. A field with no entry is just stored, shown in the form, and exposed to the app through the SDK (`manifest.get(id)`), so a new setting can ship before any behaviour exists for it.

### The editor

**Autosave.** The **Edit manifest** dialog has no Save button: changes apply as you edit, and the dialog never closes on its own. A switch or a select saves at once; a text or number field saves 400 ms after the last keystroke; the JSON view saves 800 ms after the last keystroke, and only when the text parses and passes validation. Half-typed JSON shows a calm **Typing…** and later **Invalid: …** with the first problem; it is never saved, and the last good manifest stays in force. Saves run one at a time and the newest edit wins. A pending valid change is also saved when a field loses focus, when you switch between **Form** and **JSON**, and when you close the dialog. The line under the editor reads **Saved**, **Saving…**, **Typing…** or **Invalid: …**. Use **Close** (or Escape) when you are done.

**The form** groups fields by section; the switches of a section sit together in one list, each with its help text under the label. Every control can be reached and changed with the keyboard.

**The JSON view** completes from the same schema: typing a quote at a key position lists the keys that are valid there and not yet used, with their title and description; typing a colon, or a quote after one, lists `enum` values, `true` and `false` for toggles and `examples`. The list opens by itself; Ctrl+Space opens it on demand. Use the arrow keys to move, Tab or Enter to accept and Escape to close the list. Hovering a key shows its description. After each edit the manifest is checked with `POST /v1/manifests/validate` and every JSON pointer in the result is marked on its line in the gutter. A key the manifest does not have reads `<path>: not a manifest field`, for example when an engine setting name was typed by mistake.

The view also edits like a small code editor, with no dependency:

| Key | Does |
|---|---|
| Enter | Keeps the indentation of the line; adds one level after `{` or `[`; splits `{|}` over three lines |
| Tab, Shift+Tab | Indent or outdent the line, or every selected line (Shift+Tab on a line with nothing to remove moves focus on) |
| `{` `[` `"` | Closes the bracket or quote; typing the closing character steps over it; over a selection it wraps the selection |
| Backspace | Between an empty pair (`{}`, `[]`, `""`) removes both characters |
| Ctrl+Shift+F, **Format** | Reformats the JSON with two spaces (says why when the text does not parse) |

## In the shell

**Add server → Advanced: manifest** shows the manifest as a form generated from the schema, or as JSON with live validation, and a template picker. The simple fields above it stay in sync: change the name or a switch and the manifest updates; edit the manifest and the fields follow. A shortcut's **⋯ → Edit manifest** opens the same editor, which saves as you edit. When the app opens, the shell applies `display` (fullscreen, address bar, auto-hide sidebar and header with hover reveal), the app's `theme`, and its shortcut keys.
