# Theme

A connected web app can set the whole look of the DockPanda shell at runtime, instead of the static `style.css`. The theme has three parts:

| Part | What it does |
|---|---|
| `mode` | `light`, `dark` or `system`. `system` follows the OS preference, which is the shell's default behavior. |
| `tokens` | CSS custom properties of the shell, such as `--accent`, set on the page root. |
| `css` | Optional extra stylesheet (up to 32 KB), applied through a single `<style id="custom-theme">` element. |

The theme is stored in DockPanda's settings, so it survives a restart, and every client sees a `theme.changed` [event](./events) when it changes. The user can switch the mode or reset everything from the three-dot menu: **Theme** (System, Light, Dark) and **Reset web app theme**. The menu does not leave the current page.

Any connected app can use it, with the same grant as the other API calls. See [Connect a site or app](../guide/connect-a-site).

```js
import { DockPanda } from "@dockpanda/sdk";

const client = await DockPanda.connect({ name: "Acme Dashboard" });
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

## `PUT /v1/theme`

Replaces the whole theme. Keys you leave out are cleared: a missing `mode` is `system`, missing `tokens` is `{}`, and a missing or blank `css` removes the stylesheet.

```sh
dp -X PUT http://127.0.0.1:19340/v1/theme -d '{
  "mode": "dark",
  "tokens": { "--accent": "#ff6600" },
  "css": ".rail { border-radius: 12px; }"
}'
```

The response is the stored theme. Errors: `400 invalid_request` (the stored theme is left unchanged), `401 unauthorized`.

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

The checks ignore letter case. The shell applies the theme as data: the mode is an attribute on `<html>`, every token is an inline custom property, and `css` is set as the `textContent` of one `<style>` element, so a theme cannot add markup to the shell.

An inline token wins over the palette of the chosen mode. If you set `--bg` in a `dark` theme, the page keeps that background.

## Tokens

These are the custom properties the default shell defines in `shells/default/style.css`. A token you do not set keeps the shell's own value for the current mode.

### Color

| Token | Used for |
|---|---|
| `--bg` | Page background. |
| `--surface` | Cards, menus and dialogs. |
| `--surface-2` | Quiet fills: hover rows, segmented controls, inputs. |
| `--border` | Hairlines and outlines. |
| `--text` | Body text. |
| `--muted` | Secondary text and icons. |
| `--accent` | Primary buttons, focus rings, selected state. |
| `--accent-contrast` | Text and icons on `--accent`. |
| `--accent-soft` | Tinted background behind accent content. |
| `--danger`, `--danger-soft` | Destructive actions and error states. |
| `--shadow`, `--shadow-lg` | Elevation of cards and of menus and dialogs. |
| `--backdrop` | The dimmed layer behind a dialog. |
| `--tile-fg` | Letter on a generated app tile or avatar. |
| `--tile-sat`, `--tile-light` | Saturation and lightness of the generated tile colors (the hue is per app). |
| `--knob` | The knob of a switch. |

Keep `--text` on `--bg` and `--surface`, and `--accent-contrast` on `--accent`, at a contrast ratio of at least 4.5:1.

### Spacing, radius and type

| Token | Default |
|---|---|
| `--space-1` … `--space-5` | `4px`, `8px`, `12px`, `16px`, `24px` |
| `--radius-sm`, `--radius-md`, `--radius-lg` | `8px`, `12px`, `16px` |
| `--font`, `--mono` | System UI and monospace stacks |
| `--text-sm`, `--text-base`, `--text-lg`, `--text-xl` | `13px`, `15px`, `18px`, `26px` |
| `--control` | Height of buttons and menu rows (`38px`, `44px` on touch and narrow windows) |

### Layout

`--toolbar-h`, `--rail-w` and `--bar-h` must stay equal to the offsets DockPanda uses to place page panels (58px, 64px and 56px). Do not override them; a different value makes the shell and the panels overlap. The `--safe-*` tokens come from the device's safe area and should not be set either.

## Parts

For a stylesheet in `css`, the main areas of the shell carry a stable `data-part` attribute, so you do not depend on class names: `shell`, `rail`, `toolbar`, `menu`, `profile-menu`, `stage`, `app-grid`, `card` and `dialog`.

```css
[data-part="rail"] { border-right: 2px solid var(--accent); }
[data-part="card"] { border-radius: 24px; }
```
