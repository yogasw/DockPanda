# Install

Download installers from [GitHub Releases](https://github.com/yogasw/DockPanda/releases). Every release lists the packages for each platform together with a `SHA256SUMS` file.

| Platform | Package | Notes |
|---|---|---|
| Windows (x64) | `.msi` or `.exe` (NSIS) | Uses the system WebView2 runtime. |
| macOS | `.dmg` | Drag `DockPanda.app` to Applications. The app is ad-hoc signed, not notarized: see [macOS says the app is damaged](#macos-says-the-app-is-damaged). |
| Linux | `.deb` or `.AppImage` | Uses WebKitGTK. Tested on X11 and Wayland sessions. |
| Android | `.apk` (debug build from CI) | Single-page mode. See [Android and iOS](./mobile). |
| iOS | not installable yet | CI only compiles the library. See [Android and iOS](./mobile). |

## Verify the download

Always check the installer against `SHA256SUMS` from the same release before you run it.

::: code-group

```powershell [Windows]
Get-FileHash .\DockPanda_0.1.0_x64_en-US.msi -Algorithm SHA256
# Compare the hash with the matching line in SHA256SUMS
```

```sh [macOS]
shasum -a 256 -c SHA256SUMS --ignore-missing
```

```sh [Linux]
sha256sum -c SHA256SUMS --ignore-missing
```

:::

If the hash differs, delete the file and download it again. Do not run an installer that fails the check.

## Install

::: code-group

```text [Windows]
Double-click the .msi (or .exe) and follow the installer.
```

```sh [macOS]
open DockPanda_*.dmg
# Drag DockPanda.app into Applications
```

```sh [Linux (DEB)]
sudo apt install ./dockpanda_*.deb
dockpanda --version
```

```sh [Linux (AppImage)]
chmod +x DockPanda_*.AppImage
./DockPanda_*.AppImage
```

:::

## Check that it runs

DockPanda serves a health probe on the loopback interface once it has started:

```sh
curl -i http://127.0.0.1:19340/health
# HTTP/1.1 204 No Content
```

## Try a pre-release build

Open the build workflow of the pull request you want to test, download the artifact for your platform, extract it, verify it against `SHA256SUMS`, and run it. Mention the version and commit shown on the workflow run when you report results.

## Android

CI attaches a debug APK (`dockpanda-android` artifact, with `SHA256SUMS`) to pull requests. Verify the checksum, then sideload the APK. See [Android and iOS](./mobile) for what works on a phone.

## Open links with DockPanda

The installers register the `dockpanda://` scheme on Windows, macOS and Linux (Android declares it as an intent), so `dockpanda://open?url=…` links open in DockPanda. See [Deep links](./deep-links).

## Build from source

See [Build your own launcher](./build-your-own) for the Rust and Tauri prerequisites.

After the first install DockPanda can update itself; see [Updates](./updates).

## macOS says the app is damaged

DockPanda is signed ad hoc (no Apple Developer ID), so Gatekeeper does not trust it. On first launch macOS may block it. Either right-click the app, choose **Open**, then **Open** again, or clear the download quarantine once:

```sh
xattr -d com.apple.quarantine /Applications/DockPanda.app
```

If it still says damaged, clear every file inside the bundle instead (some macOS versions have no `xattr -r`):

```sh
find /Applications/DockPanda.app -print0 | xargs -0 xattr -c
```

Releases before 0.4.4 were not signed at all, and on Apple Silicon macOS reports those as "damaged and can't be opened". Clear the quarantine as above, or install 0.4.4 or newer.
