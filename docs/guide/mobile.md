# Android and iOS <Badge type="tip" text="new" />

DockPanda also runs on phones. A phone has one window, so the app uses **single-page mode**: the same shell (start page, shortcuts, profiles, Local API settings) opens a site by navigating the app's only webview to it, and the system **Back** gesture returns to the shell.

## What works

| Feature | Android / iOS |
|---|---|
| Start page, address bar and shortcuts | Yes |
| Profiles | Kept as data. The mobile webviews **share one cookie store** until per-profile storage is proven on each OS. |
| [Local API](../reference/api) and [deep links](./deep-links) | Yes |
| Panels, panel layout, launcher fullscreen | No. These are desktop features and are reported as unavailable in [Capabilities](../reference/capabilities). |
| [Extensions](./extensions) | No |

## Get the app

- **Android:** CI builds a debug APK (arm64) for every pull request to `develop`, uploaded as the `dockpanda-android` artifact with a `SHA256SUMS` file. Verify it as described in [Install](./install#verify-the-download). It is a debug build, not a store release.
- **iOS:** CI currently only compiles the app library for device and simulator targets. There is no installable iOS build yet.

## Use with wick on a phone

Add your wick server as a shortcut and open it. Because only one page is visible at a time, wick links open by navigating the app; use Back to return to wick's shortcut.
