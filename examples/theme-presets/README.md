# Theme presets

Two ready-made themes for the DockPanda shell, set through the SDK (`client.theme.set`). Each file is the body of `theme.set()`: a color `mode`, CSS custom property `tokens` and a little `css` that uses the shell's `data-part` hooks. See the [theme reference](../../docs/reference/theme.md).

| File | Look |
|---|---|
| `ocean.json` | Light, teal accent, rounder cards. |
| `midnight.json` | Dark, violet accent, accent line under the toolbar. |

From a page that DockPanda opened (allow the site once when the card appears):

```js
import { DockPanda } from "@dockpanda/sdk";

const client = await DockPanda.connect();
await client.theme.set(await (await fetch("ocean.json")).json()); // or midnight.json
await client.theme.reset(); // back to the built-in look
```

The shell UX tests apply both presets and check that body text keeps a contrast ratio of at least 4.5:1.
