# Add Server dashboard example

A small dashboard page that uses `@dockpanda/sdk` from inside DockPanda. It creates a persistent shortcut from a server name and an HTTP(S) address, opens that shortcut, lists saved servers and toggles DockPanda fullscreen.

The page does not need a token, a port or a proxy: DockPanda gives every page it opens `window.dockpanda`, and `DockPanda.connect()` uses it. The first call shows one **Allow / Don't allow** card for the page's origin; the decision is remembered and can be flipped with **This site** in the ⋯ menu.

## Run it

1. From this directory run `npm start`. It serves the page on `http://127.0.0.1:4173` (set `PORT` to change it). The server only hands out the page and the SDK; it never talks to DockPanda.
2. In DockPanda choose **Add server** and add `http://127.0.0.1:4173` (or type it on Home) so the page opens inside DockPanda.
3. Click **Allow** on the card the first time, then add a server such as `https://example.com`. The dashboard saves a shortcut and opens it.
4. Use the fullscreen buttons to set or clear fullscreen on the DockPanda window.

To load the dashboard as the start page of a custom DockPanda shell, keep `npm start` running and run `cargo xtask dev --config examples/add-server-dashboard/launcher.toml` from the repository root.

Opened in an ordinary browser, the page says it must be opened inside DockPanda, because `window.dockpanda` only exists there.

## Tests

`npm test` runs the dashboard logic against a fake SDK client (save, open, fullscreen, refusal and unsupported-backend paths) and checks that the static server serves only the page and the SDK. The real bridge is covered by the API and SDK tests; opening the page inside the installed app is a manual check.
