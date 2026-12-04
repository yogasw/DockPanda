# Changelog

## Unreleased

- CI builds the platforms listed in `.github/build-targets`; releases include the Android APK; every secret is optional (bots and Pages skip with a notice).

- Local API: panel actions `back`, `forward`, `reload`, `stop` and `navigate` (with `url`), panels opened at a given place (`x`, `y`, `width`, `height`, `visible`), `title` on panel descriptors, overlapping visible panels when their `z` differ, and the `panel.navigated`, `panel.title` and `panel.newWindow` events.
- New windows (`window.open`, `target="_blank"`) stay inside DockPanda: an event for a connected dashboard, otherwise a new panel.
- Dashboard bridge: shortcuts with `dashboard: true` get `window.__DOCKPANDA__` on a paired origin; `DockPandaClient.fromWindow()` reads it.
- SDK: `panels.open`, `panels.navigate`, `panels.back/forward/reload/stop`, typed browser events; the default `fetch` no longer breaks in browsers.
- Linux release checksums list only the shipped .deb and .AppImage, not AppImage build tools.
