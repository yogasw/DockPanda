# Extensions

DockPanda can load a **Manifest V3** Chrome extension from a local, unpacked folder (a folder that contains `manifest.json`). Installing from a store and automatic updates are separate capabilities and are not supported yet.

## Platform matrix

| Platform | Engine | Status |
|---|---|---|
| Windows | WebView2 | Supported. A content script loaded for a profile runs only in that profile (the `mv3-local-witness` example is a manual check; the installer smoke test no longer drives it). |
| macOS | WKWebView | Not available. The system webview cannot load Chrome extension folders. A Chromium-based engine is under evaluation. |
| Linux | WebKitGTK | Not available. Same limitation as macOS. |
| Android, iOS | System webview | Not available. Extensions are a desktop feature. See [Android and iOS](../guide/mobile). |

The runtime `extensions` entry in [Capabilities](../reference/capabilities) reports the real state of the current backend. Today the HTTP backend reports it as unavailable with a reason; check it before relying on extensions.

## Install an extension (Windows)

1. Unzip the extension to a folder that contains `manifest.json`.
2. In DockPanda settings, choose the folder and the **target profile**. Review the permissions it requests.
3. Restart if prompted. The extension runs only in the profile you selected.

You can enable, disable and remove an extension from the same settings page. An extension installed for `work` does not run in `personal`.

## Try the witness example

[`examples/mv3-local-witness`](https://github.com/yogasw/DockPanda/tree/develop/examples/mv3-local-witness) is a minimal content-script extension used to prove per-profile isolation. Load it in one profile and confirm the marker appears only there.

## Known limits

- Store installation, auto-update and the full extension API surface are not verified.
- Password-manager style extensions are tracked as a risk item on the [roadmap](../project/tasks).
