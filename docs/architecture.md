# Architecture

The SDK calls `window.dockpanda`, which the host injects into the page. The host reads the page's origin, checks its permission and runs the operation in-process. The command layer resolves the requested profile through core state, and sends the validated URL and stable profile ID to the desktop host. The host creates the webview on its UI thread and reports the session identifier, which the adapter returns to the client.

The built-in launcher UI shares the same profile model. The core persists local configuration independently of webview storage. The desktop host maps the stable profile ID to its platform-specific webview storage. Site content runs in the webview, while the local shell invokes the native operations.

The versioned HTTP contract and example entry points are in the contracts and SDK directories. The capability response identifies which backend operations the current host supports.
