# Local Manifest V3 witness

This unpacked extension marks pages served on IPv4 loopback (`http://127.0.0.1/*`) with `data-dockpanda-witness="loaded"` on `<html>`. It is a test aid for the per-profile extension folder on Windows, not an app. Use trusted unpacked extensions only.

To try it:

1. Serve any page on `http://127.0.0.1:<port>/` with a static file server.
2. Find the UUID of the profile that should load it: `profiles.list()` in the SDK returns it, and so does the `profiles` entry of `state.json` in DockPanda's data folder.
3. Copy this folder to `%APPDATA%\com.dockpanda.desktop\profile-extensions\<profile UUID>\mv3-local-witness`.
4. Open the page in that profile (a new panel). The marker shows there and in no other profile.

The automated installer smoke test no longer drives this check, because DockPanda has no server a script could use to open pages in chosen profiles.
