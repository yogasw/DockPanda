# Theme presets

Two ready-made themes for the DockPanda shell, set through the SDK (`client.theme.set`). Each file is the body of `PUT /v1/theme`: a color `mode`, CSS custom property `tokens` and a little `css` that uses the shell's `data-part` hooks. See the [theme reference](../../docs/reference/theme.md).

| File | Look |
|---|---|
| `ocean.json` | Light, teal accent, rounder cards. |
| `midnight.json` | Dark, violet accent, accent line under the toolbar. |

```sh
DOCKPANDA_TOKEN=<token> node apply.mjs ocean
DOCKPANDA_TOKEN=<token> node apply.mjs reset   # back to the built-in look
```

The shell UX tests apply both presets and check that body text keeps a contrast ratio of at least 4.5:1.
