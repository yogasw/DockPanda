# Updates

DockPanda can update itself on Windows, macOS, Linux and Android without any extra setup or secret. It never installs anything on its own: it tells you a new version exists, and you press **Update now**.

## What you see

- A red dot on the menu button and on the **Update to x.y.z** menu item when a newer release exists. The menu item reads **Check for updates** otherwise, and opens the **About** panel.
- The **About** panel (menu → About, or the Updates item) shows the version, the platform, **Check for updates**, release notes, documentation and source links, and **Reinstall this version**.
- When a newer release exists it shows `current → latest`, the download size and the release notes (plain text, shortened), then **Update now** with a progress bar. Errors are shown as plain sentences, with **Try again**.
- **Reinstall this version** repairs a broken install: it downloads the release of the version you are running (looked up by its tag), verifies it against the same checksum file as an update, and runs the installer. It asks twice because DockPanda closes. It is not offered on Android and iOS.
- The app checks once a day, a few seconds after it starts, and remembers when it last did. It is quiet when you are offline.

## What happens on each platform

| Platform | File used | After the download is verified |
|---|---|---|
| Windows | `*_x64-setup.exe` (or `.msi` if there is no setup file) | Starts the installer and closes DockPanda. |
| macOS | `*_aarch64.dmg` | Opens the disk image. Drag DockPanda to Applications. |
| Linux, AppImage | `*_amd64.AppImage` | Replaces the running AppImage file in place and starts the new one. |
| Linux, `.deb` | `*_amd64.deb` | Opens the package with the system installer (`xdg-open`). |
| Android | `*.apk` | Opens the release page in the app. See the note below. |

On Android the app cannot start the system package installer yet, because that needs a plugin the app does not bundle. The About panel opens the release page instead, and you install the APK from there. iOS has no sideloading, so the updater is off.

## How it is kept safe

1. The release information comes from `https://api.github.com/repos/<owner>/<name>/releases/latest` over HTTPS. Only plain `x.y.z` tags count.
2. The app picks the file for your platform by its name and refuses any download address that is not HTTPS on a GitHub host, including after redirects.
3. Every release publishes one checksum file per platform (`SHA256SUMS-windows`, `SHA256SUMS-macos`, `SHA256SUMS-linux`, `SHA256SUMS-android`). The app downloads it from the same release, finds the installer by file name, and hashes the installer while it downloads.
4. If the checksum file is missing, does not list the installer, or the hash differs, the file is deleted and nothing runs.
5. The web page cannot choose what to download. The dialog only sends "install the latest update"; the app decides the files itself.

The integrity chain is therefore HTTPS to GitHub plus a `SHA256SUMS` file from the same release. This protects against corrupted or swapped downloads. It does not protect against someone who can publish to your GitHub release, because they could replace the installer and the checksum file together. Treat who can publish releases as the real trust boundary, and see [Install](./install#verify-the-download) to verify a download by hand.

Downloads go to the app's cache folder (`update/`), at most 600 MB, and a transfer that stalls for 30 seconds is abandoned.

## Point a fork at your own releases

The updater reads `yogasw/DockPanda` by default. A build for another launcher sets its own repository in [`launcher.toml`](../reference/launcher-toml):

```toml
[update]
repo = "acme/launcher"
```

`cargo xtask build` validates it (`owner/name`) and passes it to the host build. The repository must publish releases with the file names and checksum files above, which is what the release workflow of this repository produces.

## Troubleshooting

| Message (shown in the dialog) | Meaning |
|---|---|
| this release has no installer for this platform | The release lacks the file for your OS or CPU (macOS needs the Apple-silicon `.dmg`). |
| this release has no checksum file for this platform | The `SHA256SUMS-<platform>` asset is missing, so the app refuses to install. |
| the downloaded file does not match its checksum | The download was corrupted or altered. Try again; report it if it repeats. |
| could not replace … | The AppImage's folder holding the AppImage is not writable. Move it, or download the new one by hand. |
