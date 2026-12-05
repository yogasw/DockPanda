# Wick launcher

A DockPanda build named "Wick Desktop" (`com.dockpanda.wick`) that uses the built-in shell. The shell has a start page with saved servers and an Add server dialog with a one-tap `wick` preset.

## Build

From the repository root, on the OS you want to ship for:

```sh
cargo xtask build --config examples/wick-launcher/launcher.toml --release
```

`cargo xtask dev --config examples/wick-launcher/launcher.toml` runs the same configuration for development. Set `shell.start_url` in `launcher.toml` to your wick URL (for example `https://wick.example.com`) if the app should open it straight away. The default is empty, which opens the start page.

## Let wick use DockPanda

wick's page talks to DockPanda through `window.dockpanda` (the SDK's `DockPanda.connect()`), and only after you allow it.

1. Open Wick Desktop, choose **Add server**, tap the **wick** chip, enter your wick address and save.
2. The first time wick's page asks to use DockPanda, a card appears with **Allow** and **Don't allow**. Click **Allow** once.
3. To take the access back, open the ⋯ menu and flip **This site** for wick to **Blocked**.

The decision is per origin: scheme, host and optional port, without a path.

## Check the configuration

`cargo xtask build` validates the file first and fails with a message if the app id, name or shell assets are wrong. The xtask tests validate every `launcher.toml` under `examples/` as well.
