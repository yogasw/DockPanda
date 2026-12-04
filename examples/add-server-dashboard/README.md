# Add Server dashboard example

This local developer dashboard uses `@dockpanda/sdk` through the public DockPanda loopback API. It creates a persistent shortcut from a server name and HTTP(S) URL, opens that shortcut in DockPanda, lists saved servers, and toggles DockPanda fullscreen.

## Run it

1. Start the DockPanda desktop app and open **Settings → Local API** to copy its bearer token.
2. From this directory, run `npm start`. Paste the token at the hidden terminal prompt. The proxy listens only on `127.0.0.1:4173` and keeps the token in process memory.
3. Open `http://127.0.0.1:4173`. Add a server such as `https://example.com`; the dashboard saves a shortcut and opens it in DockPanda.
4. Use the fullscreen checkbox to set or clear fullscreen on the DockPanda desktop window.

To load the same dashboard inside a custom DockPanda shell, keep the proxy running and run `cargo xtask dev --config examples/add-server-dashboard/launcher.toml` from the repository root. The custom shell starts at the local proxy URL. No Tauri token bridge is exposed to that page.

The proxy validates its loopback bind and Host header, rejects foreign Origin values and missing per-process CSRF keys, sends no CORS headers, restricts upstream requests to `127.0.0.1:19340/v1`, and never sends the bearer token to the browser. The page's content security policy allows connections only to its own origin. Do not bind the proxy to a LAN interface or add the token to frontend code, browser storage, query strings, or static files.

## Verify the transport

Run `npm test`. The mock integration test drives the SDK through the same-origin proxy and verifies that shortcut creation, shortcut open, and fullscreen requests reach a fake loopback API with the bearer token supplied server-side. It also checks that the token is absent from the rendered page and request bodies. A separate test rejects cross-origin, missing-CSRF, and alternate-Host requests.

The integration tests use a mock API. For an end-to-end manual check, run this dashboard while DockPanda is open and verify a newly added server appears in the desktop shell and opens when selected.
