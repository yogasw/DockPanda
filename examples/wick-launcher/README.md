# Wick launcher

A DockPanda build named "Wick Desktop" (`com.dockpanda.wick`) that uses the built-in shell. The shell has a start page with saved servers, an Add server dialog with a one-tap `wick` preset, and a Local API dialog for pairing websites.

## Build

From the repository root, on the OS you want to ship for:

```sh
cargo xtask build --config examples/wick-launcher/launcher.toml --release
```

`cargo xtask dev --config examples/wick-launcher/launcher.toml` runs the same configuration for development. Set `shell.start_url` in `launcher.toml` to your wick URL (for example `https://wick.example.com`) if the app should open it straight away. The default is empty, which opens the start page.

## Pair wick with the local API

A website may call the loopback API from the browser only after you pair its origin.

1. Open Wick Desktop, choose **Add server**, tap the **wick** chip, enter your wick address and save. Saving pairs the wick origin automatically.
2. To pair it by hand instead, open the menu, choose **Local API**, type the origin (for example `https://wick.example.com`) under **Paired websites** and press **Add**. Remove an origin there to unpair it.
3. In the same dialog, copy the **Bearer token** and paste it into wick's DockPanda setting. If the token leaks, use **Revoke and replace** and paste the new one.

Only the origin is paired: scheme, host and optional port, without a path.

## Check the configuration

`cargo xtask build` validates the file first and fails with a message if the app id, name or shell assets are wrong. The xtask tests validate every `launcher.toml` under `examples/` as well.
