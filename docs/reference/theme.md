# Theme

A connected web app can set the whole look of the DockPanda shell at runtime, instead of the static `style.css`. The theme has three parts:

| Part | What it does |
|---|---|
| `mode` | `light`, `dark` or `system`. `system` follows the OS preference, which is the shell's default behavior. |
| `tokens` | CSS custom properties of the shell, such as `--accent`, set on the page root. |
| `css` | Optional extra stylesheet (up to 32 KB), applied through a single `<style id="custom-theme">` element. |

The theme is stored in DockPanda's settings, so it survives a restart. The shell applies it before its first paint (from a copy it keeps for that purpose, then confirmed by the host) and again on every change, and every client sees a `theme.changed` [event](./events) when it changes. The user can switch the mode or reset everything from the three-dot menu: **Theme** (System, Light, Dark) and **Reset web app theme**. The menu stays a menu and does not leave the current page.

Two complete examples, **ocean** (light, teal, gradients) and **midnight** (dark, violet), are in [`examples/theme-presets`](https://github.com/yogasw/DockPanda/tree/develop/examples/theme-presets); each file is the body of `theme.set()`.

Any page DockPanda opened can use it once the site is allowed. See [Permissions for pages](../guide/connect-a-site).

```js
import { DockPanda } from "@dockpanda/sdk";

const client = await DockPanda.connect();
await client.theme.set({
  mode: "dark",
  tokens: { "--accent": "#ff6600", "--accent-contrast": "#101014", "--bg": "#14141a" },
  css: ".card { border-radius: 20px; }",
});
await client.theme.reset(); // back to the built-in look
```

## `GET /v1/theme`

Returns the stored theme, or the default when none is set:

```json
{ "mode": "system", "tokens": {} }
```

`css` is present only when a stylesheet is set.

## `theme.set`

Replaces the whole theme. Keys you leave out are cleared: a missing `mode` is `system`, missing `tokens` is `{}`, and a missing or blank `css` removes the stylesheet.

```js
await dockpanda.theme.set({
  mode: "dark",
  tokens: { "--accent": "#ff6600" },
  css: ".rail { border-radius: 12px; }",
});
```

The response is the stored theme. Errors: `400 invalid_request` (the stored theme is left unchanged), `permission_denied`.

## `DELETE /v1/theme`

Resets the shell to its built-in look and returns the default theme.

## Validation

| Field | Rule |
|---|---|
| `mode` | One of `light`, `dark`, `system`. |
| `tokens` | At most 128 entries. |
| token name | Must match `^--[a-z0-9-]{1,48}$`. |
| token value | 1 to 200 characters. No `;`, `{`, `}`, `\`, control characters, `url(`, `@import`, `expression(`, `image-set(` or `src(`. |
| `css` | At most 32 KB (32768 bytes). No `@import`, `expression(`, `image-set(`, `src(`, `</style` or `\` (CSS escapes could spell a blocked word). `url()` may only point at an inline image (`data:image/…`) or a `#fragment`, never at a host. |
| other fields | Rejected. |

The checks ignore letter case. Gradients are fine: `linear-gradient(135deg, #0b5f6e, #0e7a8c)` passes, `url()` does not.

The shell applies the theme as data: the mode is an attribute on `<html>`, every token is an inline custom property, and `css` is set as the `textContent` of one `<style>` element, so a theme cannot add markup to the shell.

An inline token wins over the palette of the chosen mode. If you set `--bg` in a `dark` theme, the page keeps that background.

## Tokens

The variable names below are a **public contract**: they are documented, stable, and every part of the shell reads them, so a theme can re-tone anything. Existing names keep their meaning; new ones are added, not renamed. Every default points at a palette token, so a token you do not set keeps the shell's own look for the current mode.

The shell also writes `--app-accent` and `--tile-h` inline on single elements (the accent of an app and the hue of its tile). They belong to the app, not to the theme.

Background-type tokens (`--page-bg`, `--header-bg`, `--rail-bg`, `--menu-bg`, `--card-bg`, `--dialog-bg`, the `*-hover-bg` fills and `--scrim`) accept any CSS background value, including `linear-gradient(...)` and `radial-gradient(...)`. `url()` is never allowed in a token.

### Palette

Re-tones every part at once; each surface token below defaults to one of these. Light values are shown; dark mode has its own palette in `style.css`.

| Token | Default | Controls |
|---|---|---|
| `--bg` | `#f3f5fa` | Page background (also `--page-bg`'s default). |
| `--surface` | `#ffffff` | Default fill of the header, rail, menus, cards, dialogs and inputs. |
| `--surface-2` | `#eceff6` | Quiet fills: hover rows, segmented controls, the address field. |
| `--border` | `#d9deea` | Default hairline and outline color. |
| `--text` | `#141b2d` | Default text color. |
| `--muted` | `#566176` | Secondary text and icons. |
| `--accent` | `#2f5fe3` | Primary buttons, focus rings, selected state, active rail marks. |
| `--accent-contrast` | `#ffffff` | Text and icons on `--accent`. |
| `--accent-soft` | `#e4ebfd` | Tinted fill behind accent content and focus rings. |
| `--danger` | `#c62f3e` | Destructive actions, error text, unread dots. |
| `--danger-soft` | `#fbe9eb` | Fill behind errors and destructive hovers. |
| `--shadow` | `0 1px 2px rgb(20 27 45 / 6%), 0 8px 24px rgb(20 27 45 / 8%)` | Default elevation of cards and toasts. |
| `--shadow-lg` | `0 24px 64px rgb(20 27 45 / 28%)` | Default elevation of menus and dialogs. |
| `--backdrop` | `rgb(20 27 45 / 45%)` | Default dimmed layer behind a dialog (see `--scrim`). |

### Page

| Token | Default | Controls |
|---|---|---|
| `--page-bg` | `var(--bg)` | Page background. Any CSS `background` value, so `linear-gradient(...)` and `radial-gradient(...)` work. |
| `--page-fg` | `var(--text)` | Text color of the page. |
| `--font-heading` | `var(--font)` | Font family of `h1`, `h2` and `h3`. |

### Header

The bar above the page: app name, back/forward/reload, address field, three-dot button.

| Token | Default | Controls |
|---|---|---|
| `--app-profile-button-fg` | `var(--muted)` | Icon color of the profile button on an app card. |
| `--app-profile-button-hover-fg` | `var(--accent)` | Icon color of that button on hover and while its menu is open. |
| `--app-profile-button-hover-bg` | `var(--accent-soft)` | Fill of that button on hover and while its menu is open. |
| `--app-profile-row-bg` | `var(--surface-2)` | Fill of a row in the "Profiles of this app" dialog. |
| `--app-profile-row-border` | `var(--border)` | Outline of a row in that dialog. |
| `--header-bg` | `var(--surface)` | Fill of the header (gradient allowed). |
| `--header-fg` | `var(--text)` | Text and icon color in the header. |
| `--header-muted` | `var(--muted)` | Back, forward and reload icons. |
| `--header-hover-bg` | `var(--surface-2)` | Hover and pressed fill of header buttons. |
| `--header-border` | `var(--border)` | Line under the header. |
| `--header-shadow` | `none` | Shadow of the header (`none` by default). |
| `--header-ring` | `var(--surface)` | Ring around the update dot; set it to the header color when the header is solid. |
| `--address-bg` | `var(--surface-2)` | Fill of the address field and profile chip in the header. |
| `--offline-badge-bg` | `var(--accent-soft)` | Fill of the "Offline copy" badge shown in the header while an app's offline copy is in front. |
| `--offline-badge-fg` | `var(--text)` | Text color of that badge. |
| `--offline-badge-border` | `var(--accent)` | Outline of that badge. |
| `--offline-badge-dot` | `var(--accent)` | The pulsing dot in that badge. |
| `--offline-badge-radius` | `999px` | Corner radius of that badge. |

### Rail

The app rail (a bottom bar on narrow windows).

| Token | Default | Controls |
|---|---|---|
| `--rail-bg` | `var(--surface)` | Fill of the rail (gradient allowed). |
| `--rail-fg` | `var(--muted)` | Icon color of rail buttons. |
| `--rail-fg-hover` | `var(--text)` | Icon color on hover. |
| `--rail-hover-bg` | `var(--surface-2)` | Hover fill of rail buttons. |
| `--rail-border` | `var(--border)` | Line beside the rail and its separators. |
| `--rail-shadow` | `none` | Shadow of the rail (`none` by default). |
| `--rail-ring` | `var(--surface)` | Ring around the unread dot; set it to the rail color when the rail is solid. |
| `--rail-item-radius` | `14px` | Corner radius of rail buttons. |
| `--tile-radius` | `12px` | Corner radius of app tiles and marks in the rail and header. |

### Menu and popover

The three-dot menu and the profile popover.

| Token | Default | Controls |
|---|---|---|
| `--menu-bg` | `var(--surface)` | Fill (gradient allowed). |
| `--menu-fg` | `var(--text)` | Text color. |
| `--menu-muted` | `var(--muted)` | Icons, state text and group labels. |
| `--menu-border` | `var(--border)` | Outline. |
| `--menu-shadow` | `var(--shadow-lg)` | Elevation. |
| `--menu-radius` | `var(--radius-md)` | Corner radius of the popover. |
| `--menu-item-radius` | `var(--radius-sm)` | Corner radius of a row. |
| `--menu-hover-bg` | `var(--surface-2)` | Hover and keyboard focus fill of a row, and the track of the Theme control. |
| `--menu-sep` | `var(--border)` | Separator lines. |

### Card

App cards on the start page, and the error card.

| Token | Default | Controls |
|---|---|---|
| `--card-bg` | `var(--surface)` | Fill (gradient allowed). |
| `--card-fg` | `var(--text)` | Text color. |
| `--card-border` | `var(--border)` | Outline. |
| `--card-hover-border` | `var(--accent)` | Outline on hover. |
| `--card-shadow` | `var(--shadow)` | Elevation. |
| `--card-radius` | `var(--radius-lg)` | Corner radius. |

### Input and button

Text fields, selects, buttons and chips.

| Token | Default | Controls |
|---|---|---|
| `--input-bg` | `var(--surface)` | Field fill. |
| `--input-fg` | `var(--text)` | Field text. |
| `--input-border` | `var(--border)` | Field outline. |
| `--input-radius` | `var(--radius-sm)` | Field corner radius. |
| `--input-focus-border` | `var(--accent)` | Outline of a focused field. |
| `--input-focus-ring` | `var(--accent-soft)` | Ring around a focused field. |
| `--button-bg` | `var(--surface)` | Button and chip fill. |
| `--button-fg` | `var(--text)` | Button text. |
| `--button-border` | `var(--border)` | Button and chip outline. |
| `--button-hover-bg` | `var(--surface-2)` | Button hover fill. |
| `--button-radius` | `var(--radius-sm)` | Button corner radius. |

### Dialog and scrim

| Token | Default | Controls |
|---|---|---|
| `--dialog-bg` | `var(--surface)` | Fill (gradient allowed). |
| `--dialog-fg` | `var(--text)` | Text color. |
| `--dialog-border` | `var(--border)` | Outline. |
| `--dialog-shadow` | `var(--shadow-lg)` | Elevation. |
| `--dialog-radius` | `var(--radius-lg)` | Corner radius (top corners of a bottom sheet on phones). |
| `--scrim` | `var(--backdrop)` | The dimmed layer behind a dialog. |

### Details

| Token | Default | Controls |
|---|---|---|
| `--tooltip-bg` | `var(--text)` | Name tooltip beside a rail button. |
| `--tooltip-fg` | `var(--bg)` | Text of that tooltip. |
| `--tile-fg` | `#ffffff` | Letter on a generated app tile or avatar. |
| `--tile-sat` | `55%` | Saturation of generated tile colors (the hue is per app). |
| `--tile-light` | `42%` | Lightness of generated tile colors. |
| `--knob` | `#ffffff` | Knob of a switch. |
| `--shadow-sm` | `0 1px 2px rgb(0 0 0 / 12%)` | Small shadow of the segmented control and the switch knob. |
| `--pill-radius` | `999px` | Radius of pills: chips, badges, switch track. |

### Spacing, radius, type and size

| Token | Default | Controls |
|---|---|---|
| `--space-1` | `4px` | Spacing scale step 1. |
| `--space-2` | `8px` | Step 2. |
| `--space-3` | `12px` | Step 3. |
| `--space-4` | `16px` | Step 4. |
| `--space-5` | `24px` | Step 5. |
| `--radius-sm` | `8px` | Small radius (inputs, rows, buttons by default). |
| `--radius-md` | `12px` | Medium radius (menus, address field). |
| `--radius-lg` | `16px` | Large radius (cards, dialogs). |
| `--font` | `system-ui, -apple-system, "Segoe UI", Roboto, "Helvetica Neue", sans-serif` | Font family of the shell. |
| `--mono` | `ui-monospace, SFMono-Regular, Menlo, Consolas, monospace` | Monospace family (URLs, versions). |
| `--text-sm` | `13px` | Small text size. |
| `--text-base` | `15px` | Body text size. |
| `--text-lg` | `18px` | Heading size in cards and dialogs. |
| `--text-xl` | `26px` | Title size. |
| `--control` | `38px` | Height of buttons and menu rows (44px on touch and narrow windows). |

### Layout (do not override)

`--toolbar-h` (58px), `--rail-w` (64px) and `--bar-h` (56px) size the header, the app rail and the bottom bar. The shell measures what it really draws and reports it (with its pixel ratio) to the host, which places page and app panels right after the chrome, so panels follow these values at any display scale. The `--safe-*` tokens come from the device's safe area. Neither group is meant to be set by a theme.

### Auto-hidden bars

| Token | Default | What it sets |
|---|---|---|
| `--edge-peek` | `6px` | The strip of an auto-hidden rail or header that always stays visible. A panel never covers it. |
| `--edge-reveal-duration` | `160ms` | Slide and fade of an auto-hidden bar when it comes or goes. `0ms` turns the animation off; the shell sets it to `0ms` when the user prefers reduced motion. Write it in milliseconds. |

The hot zones (16 px from the left edge, 24 px from the top edge), the hover intent (120 ms) and the hide delay (600 ms) are fixed by the shell.

Keep `--text` on `--bg` and `--surface`, `--header-fg` on `--header-bg`, `--menu-fg` on `--menu-bg`, and `--accent-contrast` on `--accent` at a contrast ratio of at least 4.5:1.

## Parts

For a stylesheet in `css`, the main areas of the shell carry a stable `data-part` attribute, so you do not depend on class names: `shell`, `rail`, `toolbar`, `menu`, `profile-menu`, `app-profile-menu`, `stage`, `app-grid`, `card` and `dialog`. New UI parts get a `data-part` too.

```css
[data-part="rail"] { border-right: 2px solid var(--accent); }
[data-part="card"] { transition: translate .15s; }
[data-part="card"]:hover { translate: 0 -2px; }
```
