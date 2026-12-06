# Architecture

The SDK calls `window.dockpanda`, which the host injects into the page. The host reads the page's origin, checks its permission and runs the operation in-process. The command layer resolves the requested profile through core state, and sends the validated URL and stable profile ID to the desktop host. The host creates the webview on its UI thread and reports the session identifier, which the adapter returns to the client.

The built-in launcher UI shares the same profile model. The core persists local configuration independently of webview storage. The desktop host maps the stable profile ID to its platform-specific webview storage. Site content runs in the webview, while the local shell invokes the native operations.

The versioned HTTP contract and example entry points are in the contracts and SDK directories. The capability response identifies which backend operations the current host supports.

## Tauri permissions

The desktop host runs Tauri's permission system (capabilities in `crates/dockpanda-host/capabilities/`). The local shell is the webview `main`; every panel is a webview named `panel-*` that shows a remote page. App commands (`#[tauri::command]`) are open to the shell and refused to panels. Anything else a page calls, such as `tauri.event.listen`, the window and webview APIs, or the zoom script Tauri injects on macOS and Linux, is refused with "not allowed by ACL" unless a capability grants it.

| Capability | Webviews | Grants |
| --- | --- | --- |
| `shell-events` | `main` (local) | `core:event:allow-listen`, `core:event:allow-unlisten`: the shell hears the events the host emits, such as permission cards and address changes. |
| `panel-zoom` | `panel-*` (remote), macOS and Linux | `core:webview:allow-set-webview-zoom`: the page can zoom itself with the browser zoom keys. The call takes an optional webview label, so a page could also zoom another webview; zoom is all it can change. |

Grant the narrowest permission to the narrowest webview, and never give a remote panel more than a harmless one.

