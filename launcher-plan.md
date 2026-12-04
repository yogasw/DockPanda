# DockPanda — Implementation plan for a Rust desktop browser

## Implementation progress

Last updated **5 December 2026, 04.30 WIB**. The time on a finished row is the time its result was confirmed. Working PR: [DockPanda #1](https://github.com/yogasw/DockPanda/pull/1).

| Work | Status | Last checked and evidence |
|---|---|---|
| Bootstrap the repo and the `develop`, `master`, `release` branches | Done | 4 Dec 2026, 21.21 WIB |
| Push the first implementation and open a draft PR into `develop` | Done | 4 Dec 2026, 21.37 WIB · [PR #1](https://github.com/yogasw/DockPanda/pull/1) |
| Pin Rust 1.100.1 and check core, API and SDK | Done for `5810c00` | 4 Dec 2026, 22.25 WIB · [CI verification passed](https://github.com/yogasw/DockPanda/actions/runs/47363459116), 14 Rust tests, 3 SDK tests and 2 dashboard tests |
| Desktop shell, local API and Windows profile storage | Passed the baseline test on Windows | 4 Dec 2026, 22.25 WIB · [two profiles, a two-panel layout, fullscreen and a restart passed](https://github.com/yogasw/DockPanda/actions/runs/47363459116/job/145146863655) |
| Windows installer 0.1.0 x64: install, version, startup, two profiles, restart, uninstall | Done for `5810c00` | 4 Dec 2026, 22.25 WIB · [Windows x64 MSI and EXE](https://github.com/yogasw/DockPanda/actions/runs/47363459116/artifacts/15854069364). The MSI smoke test passed |
| Dashboard Add Server, shortcuts, fullscreen and panel layout | Passed the proxy and desktop control tests | 4 Dec 2026, 22.25 WIB · [CI for the two-panel layout and fullscreen](https://github.com/yogasw/DockPanda/actions/runs/47363459116) passed. The dashboard was tested against a mock API. A GUI test of the dashboard with the installed app is still open |
| OS notifications, per-panel audio, the recipe runtime and real Slack | Open | 4 Dec 2026, 22.20 WIB · an offline fixture exists; no real Slack result and no OS permission result yet |
| Native application panels | Open | 4 Dec 2026, 22.20 WIB · the backend reports the capability as not available yet |
| Linux and macOS desktop packages | Done for `5810c00` | 4 Dec 2026, 22.25 WIB · [Linux DEB/AppImage and macOS DMG](https://github.com/yogasw/DockPanda/actions/runs/47363459116). The DEB and DMG startup tests passed |
| Windows extension from a local folder | Passed the Manifest V3 test | 4 Dec 2026, 22.25 WIB · [the content script is active only in the chosen profile](https://github.com/yogasw/DockPanda/actions/runs/47363459116/job/145146863655) |
| Squash batch to master, Gemini changelog and GitHub Releases publishing | Being verified | 4 Dec 2026, 22.25 WIB · the local test holds publishing back when a remote asset changes. The fix was pushed in `ac1944e`. The SDK tarball install test passed in the [latest CI](https://github.com/yogasw/DockPanda/actions/runs/47364726108), together with Windows and Linux. The latest macOS job is still queued and the earlier application commit already passed. GitHub and Gemini publishing have not been tested end to end |
| Website pairing (CORS allowlist) for the local API: `GET/PUT /v1/origins`, Private Network Access preflight, other origins rejected with `origin_not_allowed` | Done for `50f9edc` | 5 Dec 2026, 04.05 WIB · 17 local Rust tests, clean clippy, 4 SDK tests · [CI passed on all platforms](https://github.com/yogasw/DockPanda/actions/runs/47425040888) |
| New built-in shell: shortcut start page, Add server dialog with the wick preset, Paired websites, errors with Retry, mobile 360–390 px | Done for `1408ae7` | 5 Dec 2026, 04.15 WIB · Chromium tests at 1440×900, 800×600, 390×844, 360×640 light/dark, 18 interaction steps passed · [Windows/Linux/macOS build passed](https://github.com/yogasw/DockPanda/actions/runs/47426950854) |
| Link `dockpanda://open?url=…&profile=…` (section 3) | Desktop build passed, click test on the OS open | 5 Dec 2026, 04.25 WIB · validation in the core with 3 tests, registered by the installer and an Android intent · [Windows/Linux/macOS build passed](https://github.com/yogasw/DockPanda/actions/runs/47426950854). Clicking the link from a browser on an installed machine has not been tested |
| Android and iOS mobile targets (single-page mode) | Being verified | 5 Dec 2026, 04.30 WIB · the iOS library compiles for device and simulator in [CI](https://github.com/yogasw/DockPanda/actions/runs/47426950854). The Android APK build fix was pushed in `d090c32`. iOS signing does not exist yet |
| VitePress documentation, landing page, tasks page, GitHub Pages workflow | Done, published after the merge to `develop` | 5 Dec 2026, 04.20 WIB · docs build with no dead links, Chromium desktop and 390 px tests |
| `examples/wick-launcher` example and the wick integration (Apps dock, open in DockPanda, links without a token) | Done | 5 Dec 2026, 04.30 WIB · xtask configuration tests passed, the Add and open flow was tested in Chromium against a mock API |
| In-app browser for dashboards: panel actions `navigate/back/forward/reload/stop`, opening a panel at a given position, overlapping panels with different `z`, events `panel.navigated/title/newWindow`, new windows staying in DockPanda, the `window.__DOCKPANDA__` bridge for `dashboard` shortcuts, SDK `fromWindow/panels.open/navigate`, the Build an in-app browser guide | API, core and SDK done on branch `feat/in-app-browser`; the desktop host side is written but not compiled in this environment (no webkitgtk), so it is untested until CI | 5 Dec 2026 · local Rust tests passed (core 10, API 20), clean clippy, 11 SDK tests. The stacking order between panels depends on the platform and must be verified on each OS |
| Sites as installed apps (PWA style): the Add server dialog reads the manifest, title, icon and theme color through `POST /v1/apps/inspect` (fetched server side, limits of 5 seconds, 2 MB of HTML, 512 KB manifest, 256 KB icon, 5 redirects), shortcuts store `icon` (png/svg/webp/ico data URL, max 256 KB), `themeColor`, `standalone` and an `isolated` option (profile `app-<name>`), tiles use the real icon with the theme color, a mode without an address bar in the built-in shell, SDK `apps.inspect`, the Install a site as an app guide | Core, API, SDK and shell done on branch `feat/web-apps` (on top of `feat/in-app-browser`); the new host commands `inspect_app` and `create_shortcut` are written but not compiled in this environment (no webkitgtk), so they are untested until CI. Chrome without an address bar is run by the built-in shell (the toolbar stays 58 px, its content replaced by the app name and icon); a separate OS window for an app does not exist yet | 5 Dec 2026 · local Rust tests passed (core 15, API 31 including a local test server for real fetches), clean clippy, 14 SDK tests, the shell checked in Chromium at 1440×900 and 390×844, light and dark. Clicking the icon from the OS and behavior on real sites have not been tested |
| In-app updates on all platforms without a new GitHub secret: core module `update` (parse and compare semver, pick an asset per platform: Windows `*_x64-setup.exe` then `.msi`, macOS `*_aarch64.dmg`, Linux `.deb` or AppImage, Android `.apk`, read `SHA256SUMS-<platform>`, verify SHA-256), a verified download in the API crate (HTTPS to GitHub hosts only, 600 MB limit, the file is deleted when the hash does not match or the checksum is missing), host commands `check_update`, `pending_update`, `install_update` with the events `update-progress` and `update-available`, a daily check at start, `[update] repo` in launcher.toml for forks, an Update menu item with a marker dot and a progress dialog in the shell, the Updates guide | Core, API, xtask and shell done on branch `feat/updater` (on top of `feat/web-apps`). The host code (`updater.rs`, desktop and mobile commands) is not compiled in this environment (no webkitgtk), so it is untested until CI. Android only opens the release page because the system package installer needs a plugin that does not exist yet; iOS is not supported. Integrity = HTTPS + SHA256SUMS from the same release, so it does not protect against someone who can publish releases | 5 Dec 2026 · local Rust tests passed (core 27 including 12 update tests, API 37 including 6 download tests with a fake source, xtask 4), clean clippy, the shell checked in Chromium at 1440×900 and 390×844, light and dark, with a preview mock (badge, menu, dialog, progress, checksum failure, already up to date). A real install per OS has not been tested |
| App-centered built-in shell: an app rail on the left (a bottom bar in a narrow window) with real icons, an active marker, Home and Add; the header shows the active app, a profile chip (a custom popover, not a `<select>`), back/reload and the ⋮ menu; the ⋮ menu is now a popover that does not leave the app (Home, Add server, Profiles, Show address bar, Create desktop shortcut, Local API, Updates, Fullscreen, About) and the panel is hidden while a popover/dialog is open; apps have no address bar by default, with a per-app `showAddressBar` option (core, API create/update, SDK, OpenAPI); an app's profile can be changed from the header (`update_shortcut`) or created on its own through `isolated`; the link `dockpanda://open?shortcut=<uuid>` and the trusted host command `create_desktop_shortcut` (Windows `.url`, Linux `.desktop` in the application menu and `~/Desktop`, macOS `.webloc`; mobile answers unavailable); page panels on Windows no longer use WebView2's built-in pinch and zoom hotkeys (`SetIsPinchZoomEnabled(false)`, zoom control off; the `webview2-com` and `windows-core` dependencies are Windows only, at versions that are already locked), so a touchpad pinch reaches the page; the About panel contains the version, the platform, Check for updates → Update now with progress, Reinstall this version (`install_update{reinstall}` uses the same verified download, the release looked up by the running version's tag) and links to the release notes/docs/source, an update dot on the ⋮ button from the `update-available` event; the host shifts panels to the right while the rail is shown (`--rail-w` 64 px, `--bar-h` 56 px at ≤640 px, in sync with `chrome_insets` in desktop.rs) | Core, API, SDK, shell and docs done on branch `feat/app-shell` (on top of develop). The host code (panel offset, WebView2 pinch, `update_shortcut`, `create_desktop_shortcut`, `app_info`, reinstall, shortcut link handling) is written but not compiled in this environment (no webkitgtk), so it is untested until CI. The unread dot on the rail is rendered but the host does not send the `shortcut-unread` event yet; the Linux AppImage app uses the `$APPIMAGE` path | 5 Dec 2026 · local Rust tests passed (core 38 including the shortcut link parser and the OS shortcut file builder, API 36 including the reinstall path, xtask 4), clean clippy, SDK tests, the shell checked in Chromium at 1440×900, 800×600, 390×844 light and dark (Home, an app without an address bar, address bar on, the ⋮ menu over an app, the profile popover, the Add server dialog, the About panel with update progress). Clicking an OS shortcut and panel placement on each OS have not been tested |
| Startup time and memory measurement on CI runners | In progress | 5 Dec 2026 · `scripts/measure-startup.py` runs in the Windows MSI, Linux DEB and macOS DMG smoke steps: first launch after install, then 10 warm launches (median and maximum to `/health` 204 and to a visible main window), total RAM of the app plus WebView processes when idle and with two profiles showing one local page each. Writes `perf-<os>.json` and a step summary with the runner image and specs; the 2 s warm-median target is reported, not enforced. Verified locally against a fake app only; real runner numbers pending the first CI run on `feat/measure-and-devices` · see `docs/project/ci-measurements.md` |
| Cold vs warm Actions cache measurement | In progress | 5 Dec 2026 · `.github/workflows/measure-cache.yml` (manual) runs the `pr-check` jobs twice on one ref, first with a unique Rust cache key suffix, then with the normal key, and writes a duration table to the step summary. Pending a first dispatch on GitHub · see `docs/project/ci-cache.md` |
| Android install and launch on a device | In progress | 5 Dec 2026 · job `android-emulator` builds an x86_64 debug APK, installs it on an API 34 x86_64 emulator (`reactivecircus/android-emulator-runner` pinned by full SHA), launches it, waits for the displayed activity or `/health`, and uploads a screenshot and logcat. Pending the first CI run; a physical device is still untested |


Implementation status of the specification for Luna. The delivery priority is the Rust core, the API contract, the SDK, the build tooling and a minimal browser shell. Sections 11–17 set the order of work and how the evaluator accepts the result. The product scenarios in sections 4–9 become specific capability tests. The release targets cover Windows, macOS and Linux. Windows is the first prototype platform. Per-OS support and extension compatibility will be marked after testing on target devices.

## 1. User experience

When the app opens for the first time, the cursor is in the address field. The user types a URL, presses Enter, and the page opens in the local `default` profile. The toolbar provides back, forward, reload, the address of the active page and a profile picker. This flow works without a service account, integration setup or a connection to an application backend.

The user can create profiles such as `office` and `personal`, then open the same site in two windows at once. The window shows the name of the active profile. Cookies, site storage and logins follow the profile when the app is opened again, as long as the session is still valid on the site's side.

## 2. Architecture and target platforms

The Rust core manages profiles, windows, URL validation and the operation of opening pages. The local toolbar and the API call the same Rust operations. Site content opens as the main page of a webview. The Rust core checks every native command. A paired main page receives a limited bridge according to the user's permission. A profile uses a stable internal ID so a change of display name does not break a session.

Tauri + Wry is the initial candidate. The final engine choice follows tests of profiles, extensions, and interactive Slack with notifications and sound in the prototype phase.

| Target | Engine for the prototype | What must be proven |
|---|---|---|
| Windows | WebView2 | Two persistent profiles and a Chrome extension from a local folder |
| macOS 14+ | WKWebView | Separate storage per profile and session recovery. Version 14 is the proposed minimum for named persistent storage |
| Linux | WebKitGTK | A data directory per profile, navigation, and startup on Wayland and X11 |

## 3. Integration contract v1

A local application can call `open({ url, profile? })` over HTTP on the loopback address of the user's device. The browser settings show the API address and provide a local token that can be revoked. Wick and other applications use the same contract. A loopback address on a remote server points to that server itself.

| Operation | Behavior |
|---|---|
| `POST /v1/windows` | Accepts JSON with an absolute HTTP(S) URL and an optional profile ID. Every successful request creates one web panel inside the launcher's main window |
| Profile omitted | Use the local `default` profile |
| Success | HTTP 201 after the panel is created and navigation has started. The response contains `windowId` and `profile`. The page may show a network error after that |
| Failure | 400 for invalid input, 401 for a wrong or empty token, 404 for an unknown profile, 500 if window creation fails. The response contains a stable error code |

Example request for a client that already has a local token:

```http
POST /v1/windows HTTP/1.1
Authorization: Bearer <local-token>
Content-Type: application/json

{"url":"https://example.com","profile":"office"}
```

Example response:

```json
{"windowId":"win-42","profile":"office"}
```

The API accepts connections only through loopback and checks the token before running an operation. The site being opened does not obtain the token, shell access, or access to other profiles' data. The proposal for a button on an external site is a link `launcher://open?url=...`. The OS opens the registered application, then the application validates the target URL and uses the default profile. This path can be used while the local HTTP service is not running yet. Verify the registration and the click behavior on each OS before release.

## 4. Chrome extensions

The first experiment targets loading one Manifest V3 extension from a folder that contains `manifest.json`. Installation through the Chrome Web Store, automatic updates and the coverage of the extension API are separate capabilities that must be verified.

| Platform | Initial candidate capability | Test plan |
|---|---|---|
| Windows | Tauri provides a WebView2 option to load an unpacked Chrome extension | Test loading from a folder, content scripts, storage, service workers, and buttons and popups if the extension uses them |
| macOS | Tauri does not provide loading a Chrome extension folder through WKWebView | If the same Chrome package is needed here, test Chromium-based engine candidates |
| Linux | The Tauri/WebKitGTK extension path loads native Linux modules in `.so` format | Test a Chromium candidate to run the same Manifest V3 package |

The user installs from the local settings. Show the requested permissions and the target profile. Test enable/disable, removal and restart, and make sure an extension installed for the office profile runs only in that profile. Record the result per extension, engine version, feature and OS.

**Decision before choosing the engine.** If the requirement includes the same Chrome extension package on all three OSes, compare a system webview prototype with a Chromium-based candidate using the same test package. Choose after testing the APIs that are actually used, the extension interface, distribution size, RAM and the engine update path. Chrome Web Store support needs its own proof.

Implementation references: [Wry and desktop platforms](https://docs.rs/wry/latest/wry/) · [Tauri WebviewBuilder, profiles and extensions](https://docs.rs/tauri/latest/tauri/webview/struct.WebviewBuilder.html).

## 5. Stages and completion criteria

1. **Engine prototype.** Run one URL on each OS. Open two test accounts on the same site in two profiles, close all processes, then check the accounts after a restart. Run the extension tests above before fixing the final engine. Record the time from launch until the address field is ready to type and the total process RAM with one and with two profiles.
2. **Standalone browser.** Provide minimal navigation controls for standalone use, profile creation and selection, a new window, and navigation error messages. Test redirects, back/forward buttons, login and popups on the target sites. Record SSO flows restricted by the provider.
3. **API and integration.** Test the example request from a generic local application, including two simultaneous requests, a wrong profile and a revoked token. Test clicking a link from a web page when the browser is closed and when it is already running.
4. **Distribution.** Install the package on a clean machine for each OS. Repeat the navigation, profile and API tests on the installed package. Publish the list of OS versions, runtimes and extensions that actually passed.

The base release is ready when users on all three OSes can open a URL directly, keep two separate sessions, and open a window through an independent API client. Extension capabilities are listed according to the test matrix.

## 6. Application windows inside the dashboard

When the user opens a paired dashboard and clicks an icon, the launcher shows an interactive panel inside its main window. The dashboard controls the position, size, stacking order, minimize and restore of panels. A second click on the icon activates the panel that is already open. The icon of an application with several windows shows a title picker. The user stays in the workspace while switching panels.

| Target | Panel content and interactions that must work |
|---|---|
| WhatsApp Web or Slack Web | A webview owned by the launcher follows the panel bounds and the local profile. The user can type, scroll and switch panels. |
| VS Code desktop | Show the chosen native application window. The user can edit and save documents directly from the panel. |
| File Explorer | Show the chosen folder window. The user can open folders and scroll the list from the panel. |
| Slack or WhatsApp desktop | Run a test per application and OS before enabling the desktop option in the dock. |

### Integration and feasibility

The dashboard reads the catalog of allowed applications and asks the launcher to place a target in a slot through the proposed operation `openPanel(target, slotId)`. The dashboard sends changes of geometry and visibility. The launcher returns the panel ID and status. The dashboard origin needs pairing to access the catalog and the desktop windows the user chooses. The permission ends when the pairing is revoked or the page moves to another origin.

Test a child webview for web content. For desktop applications, build a Windows prototype that places the application window inside the host. If direct embedding fails, evaluate a local window capture with input forwarding limited to the chosen window. Measure latency and check keyboard focus, menus, dialogs, DPI and window recovery when the launcher is closed. On macOS and Linux, make a separate assessment per backend and OS permission. If a target is not supported yet, show the status in the panel. Opening an external window is available only as a separate action chosen by the user.

### Workspace acceptance criteria

- [ ] Click WA Web, type a draft message, resize the panel, then switch to another panel and come back. The profile and the panel content stay as they were.
- [ ] Click VS Code desktop, edit and save a test file. Open the Explorer panel and enter a subfolder without leaving the launcher.
- [ ] When two application windows are already open, pick one. Input reaches only the chosen target. The dashboard menu stays usable above the panel.
- [ ] Test minimize, restore, close, the save dialog and permission revocation. Record the result per application and OS. Mark the native panel feature as available only after interaction inside the launcher passes for that combination.

## 7. Dashboard API, server shortcuts and fullscreen

The launcher provides functions and events. The dashboard is free to decide the UI for Add Server, the dock, menus and settings. In dashboard mode, show the target URL with as few launcher controls as possible. Provide a local way to leave fullscreen and to revoke pairing.

Add Server flow: the user fills in a URL and a name, the dashboard saves a local shortcut, then opens it with the fullscreen option. A shortcut stores an ID, URL, name, profile and display preferences. A pinned shortcut can be reopened after a restart. A new URL opens with ordinary page rights. Pairing is done separately for each origin that wants to use the bridge. An optional OS desktop shortcut can refer to the stored ID.

| Proposed bridge function | Result |
|---|---|
| `shortcuts.create({name, url, profile?, fullscreen?})`, `list()`, `update(id, changes)`, `remove(id)` | Manage the list of local servers and applications. The default profile is default. |
| `shortcuts.open(id, options?)` | Opens the target or activates the existing panel. A per-call option can override the fullscreen preference for that opening. Returns the panel ID. |
| `panels.focus(id)`, `panels.hide(id)`, `panels.show(id)`, `panels.close(id)` | Control the panel lifecycle. Hide keeps the session alive. Close releases the panel. |
| `window.setFullscreen(enabled)`, `panels.maximize(id)` | Fullscreen sets the launcher window on the OS screen. Maximize fills the dashboard area with one panel. |
| `notifications.getPermission(panelId)`, `requestPermission(panelId)`, `setPolicy(panelId, policy)` | Check the permission, raise the local permission dialog, and choose handling by the OS or by the dashboard. The user's decision and quiet mode still apply. |
| `audio.setMuted(panelId, value)`, `audio.playCue(soundId)` | Control panel audio or play a registered notification sound according to permission. Choose one sound source per notification. |
| `capabilities.get()`, `events.subscribe(types, handler)` | Report backend support and the actual permissions. Send changes of panel state, fullscreen, available notifications, notification clicks and badges if the source provides them. Provide an unsubscribe function. |

The web uses bridge version v1. A local client uses authenticated HTTP v1 for the same operations and an authenticated event stream. Use the same panel ID as the `windowId` wire field of the URL-opening API. Events are filtered per client, origin, panel and allowed profile. The default payload contains the ID and the event type. Message previews follow permission and privacy preferences. Return a reason if permission is denied or the backend does not support the feature yet.

Example use from the Add Server button on a paired dashboard:

```js
const shortcut = await launcher.shortcuts.create({
  name: "Office",
  url: "https://office.example",
  fullscreen: true
})
await launcher.shortcuts.open(shortcut.id)
```

### Dock and custom notification icons

The dashboard can pin many shortcuts, including two Slack shortcuts with different profiles. Each shortcut stores a name and an icon chosen by the user through the optional `iconId` field on `shortcuts.create` and `shortcuts.update`. The dashboard renders the dock outside the web content area so the icons stay available while another web panel is active. The launcher keeps the link between shortcut, panel and profile.

When a Slack DM arrives, the dashboard receives an event for the allowed profile, puts a dot on the related Slack icon and shows an in-app banner with the same custom icon. If the source provides an unread message count, the dashboard may show that number. An incoming message keeps the focus on the active panel. Clicking the banner activates the Slack panel and the target conversation. For OS banners, use an identity or icon that the platform allows.

Acceptance test: set a custom icon on the office Slack shortcut, open another web panel, then send a DM from a second test account. Make sure the focus stays on the active web page, the office Slack icon is marked, other profiles' icons stay as they were, and one click on the banner opens the right DM. Repeat after a restart to check that the icon persists.

## 8. Slack inside the launcher as a workspace release requirement

Test Slack Web in an interactive panel with a persistent profile as the first path. The user must be able to log in, open channels, and read and send messages from the panel. Evaluate an embedded Slack desktop if the web engine fails to meet the need. Set support based on the actual results on each backend.

- [ ] Pair a test dashboard and run the Add Server flow through the API. Restart, open the same shortcut, check the profile and fullscreen, then leave fullscreen through the API and the local control.
- [ ] Use a second test account to send a DM and a mention. With the Slack panel hidden and the launcher still running, check one banner and one sound according to the settings. Repeat while the launcher is minimized. Click the notification and make sure the launcher reopens the right panel and conversation.
- [ ] Test the Slack sound source and the launcher-managed sound separately, including mute, denied permission, quiet mode and two profiles. Make sure a message from one profile does not appear in another profile's dashboard.
- [ ] Test delivery when the connection returns and when the panel is closed. Record push support while the whole launcher process is stopped as a separate capability per OS. Measure the result with real Slack messages before marking the feature available.
- [ ] On a machine that fails to deliver events, report the limited capability and evaluate an alternative engine before declaring the Slack integration ready.

Test reference: [Slack notification settings](https://slack.com/help/articles/201355156-Configure-your-Slack-notifications).

## 9. Integrations built by web developers

The initial flow stays short. Enter a URL or server address, open it, then choose Save as shortcut. A plain shortcut works right away. If the server offers an extra integration, the user can install it for a chosen profile. The icon, name and URL stay usable when the recipe is disabled.

| Author | Interface and responsibility |
|---|---|
| Dashboard developer | A JavaScript/TypeScript SDK for panels, dock, shortcuts, badges, notifications and layout. The dashboard's UI, filters and theme are decided by its author. |
| Web service owner | Import the SDK through npm or as a browser ES module. Send status from the application's own data, for example the unread chat count whenever it changes. |
| Recipe author for third-party sites | Install an integration package containing a manifest, JS scripts, CSS and optional assets. The code reads the page state that is available and sends the result through the panel SDK. The author maintains the rules when the site changes. |
| Rust launcher | Provides the runtime, API version documentation, data types, examples, permissions, profiles, event delivery and OS capabilities. Report support through capability discovery. |

### Distribution and access limits

A server owner can advertise a manifest URL through a link element on the start page. A dashboard can also offer a manifest URL explicitly. At install time, the launcher shows the publisher, the version, the list of target origins and the requested capabilities. Store the versioned package with verified asset integrity. New rights need approval. After the user disables a recipe, release its handlers and styles. Run the adapter JS only on the matching panel origin, in an isolated context with the allowed DOM and panel API access. The desktop API and the dashboard token stay outside this context.

The SDK can be published as an npm package without requiring Node.js to run inside the panel. The manifest declares the API version, the target domains, the JS and CSS entries, icons, and theme or emoji assets. A theme controls colors and appearance. An adapter can show custom emoji locally. Support for sending those emoji as messages follows the service's capabilities.

### Proposed contract for recipes

- `ctx.badge.set({count})` replaces the absolute number for the current shortcut instance and profile. Use 0 to clear the badge. If the count is not available, send an unknown status and use an activity indicator only when there is a relevant event.
- `ctx.notifications.publish({id, title, action})` sends a selected notification with a stable ID to the launcher. The user's policy decides the banner and the sound. For one message source, choose one notification path so the bridge and the built-in notification do not duplicate the banner.
- The package CSS applies only to the target panel. A notification click event is forwarded to the adapter to open the conversation according to the local action in the originating profile. Unload cleans up listeners before the adapter is installed again.

**WhatsApp example.** A rule chosen by the user counts unread private chats and skips groups and muted chats. For two private chats, one group, and one muted private chat, the expected badge is 2. After one of the chats is read on another device, the badge must return to 1 after synchronization. Test view changes, a chat list that is only partly loaded, reload, and two profiles. If the source is not enough to compute the total, report that status. The per-service logic lives in the recipe.

**SDK test.** Build a separate dashboard example and recipe example using only the public documentation. Test Add Server from a plain URL, installing through a manifest, theme/emoji, badge filter and reset, notification click, permission revocation and version update. The integration is considered portable once the examples work without special changes to the Rust core. The format and function names above are proposals for this launcher.

Design reference: [Franz recipe documentation](https://github.com/meetfranz/plugins/blob/master/docs/integration.md).

## 10. Further development

Crash recovery, a tray, autostart, and packaging of OS desktop shortcuts can follow after the API and Slack flows pass.

## 11. Core product and reference implementation

Users of the official installer can type a URL right away. Other developers can install a dashboard from a URL or replace the whole built-in shell and compile the app with their own identity. Both paths use the same contract. All Slack-, WA- and Wick-specific logic lives in adapters, recipes or examples. The full desktop backend remains a separate test target.

| Component handed over by Luna | Boundary and output |
|---|---|
| Cargo workspace and Rust core | The model of profiles, shortcuts, panels, permissions, events and commands. Core tests run without a GUI or an OS SDK. Stable UUID IDs for profiles/shortcuts; panel IDs live only within one session. |
| Rust desktop host | Connects core operations to the browser engine and the OS on the UI thread, and handles single-instance activation. The backend announces the features that are available, with a reason when limited. |
| Contract, transport, SDK | Keep OpenAPI v1 and the versioned event/manifest schemas in the repo. HTTP, the bridge and the SDK use the same Rust dispatcher. The TypeScript SDK provides types from the contract, ESM, documentation and examples in an npm tarball that can be installed locally. |
| Built-in minimal shell | A URL field, back/forward/reload, profiles, access to local settings, a shortcut to leave fullscreen. The user can open a new URL on a clean install without server configuration. |
| Custom shell kit | Provide a small template, a build configuration, a project CLI and a step-by-step guide to replace the web assets, icon, product name, application ID and start page. The example shell is a small dock with Add Server. |
| Recipe example | A deterministic web fixture for badge, toast, sound and click. One real integration is used for the compatibility evaluation. The core can still be tested while the third-party service is offline. |

### Two builds from the same source

The CLI contract to provide: `cargo xtask doctor` checks the toolchain, OS dependencies and runtime version. `cargo xtask dev --config launcher.toml` opens the default shell. `cargo xtask build --config examples/custom-shell/launcher.toml --release` produces a local package of the custom variant for the host OS. Provide xtask aliases in the repo, a valid example configuration, and the list of build output paths in the CLI output. The Rust toolchain is pinned in rust-toolchain.toml and Cargo.lock is committed. The SDK build uses one JS lockfile.

The minimum configuration covers `app.id`, `app.name`, `app.icon`, `shell.assets_dir` and an optional `shell.start_url`. Reject an invalid ID or an assets directory without an HTML entry, with a message that names the field. Store profile data, permissions and credentials per application ID. Replace the shell through the config, then build from a clean checkout without editing the core crates. Test the result by cutting the connection to the Wick server. The built-in shell still opens a local page and the custom shell still shows its own UI.

## 12. The v1 contract that must be testable across clients

Keep the simple endpoint in section 3. Set this table as the initial contract for operations whose behavior was only described before. Keep example JSON requests, responses and errors next to the schema. A change that breaks compatibility needs a new major version.

| SDK function | HTTP under /v1 | Expected result |
|---|---|---|
| capabilities.get, profiles.list/create | GET /capabilities, GET/POST /profiles | Features with available and reason. A profile has an id and a name. |
| shortcuts.list/create/update/remove/open | GET/POST /shortcuts, PATCH/DELETE /shortcuts/{id}, POST /shortcuts/{id}/open | A persistent shortcut ID. Two simultaneous open calls for the same shortcut activate one panel within one workspace. |
| apps.list, windows.listNative | GET /apps, GET /apps/{appId}/windows | The allowed catalog, iconId, window title and supported actions. A reference to a session target that no longer exists produces 404. |
| openPanel, panels.list | POST /panels, GET /panels | A web target with a url, or a native one with an appId and an optional nativeWindowId. slotId refers to a slot owned by the dashboard. The panelId in the response refers to the same value as windowId in the compatibility operation of section 3. |
| panels.setLayout | PATCH /panels/layout | Apply one batch per workspace containing a revision and items with id, x, y, width, height, z and visible. Coordinates are CSS pixels relative to the content area. The host handles DPI. Reject the whole batch if it is invalid. A stale revision produces 409. |
| panels.focus/hide/show/maximize/close | POST /panels/{id}/actions | The body action matches the operation name. A normal close honors the save dialog. Hide keeps the session. |
| window.setFullscreen | PUT /window/fullscreen | The body has a boolean enabled. Return the actual state after the OS transition. |
| notifications.getPermission/requestPermission/setPolicy | GET /panels/{id}/notification-permission, POST on the same path, PUT /panels/{id}/notification-policy | A granted/denied/prompt status and a delivery choice of os/dashboard/silent. |
| audio.setMuted/playCue | PUT /panels/{id}/audio, POST /audio/cues/{id}/play | Mute applies per panel. A cue must be registered and honor the user's sound policy. |
| events.subscribe | GET /events, SSE | An event has an id, type, timestamp, profileId, an optional panelId and a typed payload. A client can unsubscribe. |

Commands return an error shaped like `{"error":{"code":"permission_denied","message":"…"}}`. Use 403 for insufficient permission, 409 for a conflict, and 422 for a feature that exists in the contract but is not supported by the backend. An invalid token follows the 401 of section 3. For events, define the initial set panel.changed, panel.closed, window.fullscreenChanged, badge.changed, notification.received, notification.clicked and capabilities.changed. After a reconnect, reload the panel and badge snapshot through GET /panels before rendering again. Use stable notification IDs so a retry does not produce a double sound. Test permissions in the dispatcher before running a command. A general content browser can still be used without the bridge.

## 13. GitHub Actions and the build budget

Install three workflows in the implementation repo. Run the same build/test commands through the local CLI and CI so Luna or the evaluator can reproduce a failure outside Actions. Day-to-day development builds happen locally. The defaults below are an initial budget, not a measurement or a billing guarantee.

| Workflow | Trigger and runner | Work and initial limits |
|---|---|---|
| pr-check | pull_request on the integration branch. One Ubuntu job classifies the diff against the merge base, then runs the relevant checks. | Docs only: validate the changed examples/schemas, skip compilation. Core/API: fmt, clippy and test --locked for the related crates. SDK: locked install, typecheck, tests and the ESM example. A change to a lockfile, the dispatcher or the toolchain widens the checks. Timeout 15 minutes. Builds no installer. |
| platform-check | workflow_dispatch with one OS choice and a SHA. Use it for native adapter changes, engine dependencies or platform fixes before merge. | Run the desktop build and a smoke test on the chosen OS. Keep the result and the duration. Initial timeout 30 minutes. Include local evidence if an interactive GUI is not available on the runner. |
| release | An automatic PR master → release after a version batch lands on master. | Validate and build automatically on opened, synchronize or reopened. After the merge, verify and publish the same artifacts automatically according to section 17. Initial build timeout 45 minutes per target. |

1. **Prevent double builds.** A PR uses a concurrency group based on the workflow and the PR number with cancel-in-progress. Avoid a second push build on the same PR SHA. A candidate build uses a group per PR. Publishing is serialized per version and is not cancelled midway. Use one status for the PR that still completes for documentation changes. If the classifier fails, run the full Ubuntu check. Avoid a three-OS matrix or a cron on every push.
2. **Rust cache.** Cache the downloads of the Cargo registry and git dependencies. Cache the compiled dependency artifacts selectively, separated by OS, architecture/target, compiler identity, build profile, features/backend and the Cargo.lock digest. Include build configuration that affects the ABI. Use the cache of unchanged dependencies when the application source changes. Build and run tests against the current checkout on both a hit and a miss. A cache miss can always build from scratch. Keep the shared compile cache from trusted builds only, and do not let a PR write the release namespace.
3. **JS and artifact cache.** Cache the package manager downloads by OS and lockfile. Do a locked install on every run. Do not cache tokens, browser profiles, vaults, user directories, final installers or whole target directories without a size selection. Keep diagnostic artifacts only on failure, with an initial retention of 3 days. Candidate packages 7 days in Actions or directly as draft release assets. Promote the verified candidate assets against the merged tree.
4. **Access and recovery.** Set permissions contents:read on verification. Give contents:write only to the release publishing job. A PR build receives no signing keys. Pin third-party actions to a reviewed commit. If distribution signing is needed and the credentials are not available yet, report the unsigned artifact as an internal candidate. Retry only the failed job. A re-release must verify the SHA and the checksum before reusing assets.
5. **Measure usage.** Record in the job summary: the change class, the target, hit/miss, restore time, compile, test and total runner-minutes per OS. At the start of the project, use the runs that are really needed for a cold and a warm baseline with a small source change. The initial target for an ordinary PR is warm ≤5 minutes on Ubuntu and docs-only ≤1 minute. Compare the median of five runs of the same kind once they exist. Check the actual billing in the repo account for billed minutes and storage. A per-job timeout does not limit the monthly total. Without a budget figure from the owner, keep native builds manual and record the estimate before widening the matrix.

Documentation: [GitHub Actions workflow syntax](https://docs.github.com/en/actions/reference/workflows-and-actions/workflow-syntax) · [Dependency caching](https://docs.github.com/en/actions/reference/workflows-and-actions/dependency-caching).

## 14. Luna's order of work and the independent evaluation

| Stage | What Luna hands over | How the evaluator decides a pass |
|---|---|---|
| M0 — Engine risk | A Windows prototype and an alternatives matrix with engine versions, OS and the decision. Early tests of Slack, MV3 extensions, LastPass and one native panel. | LastPass from the official source with a test vault: open the extension UI, log in/MFA if needed, unlock, autofill a dummy account in a panel, lock, restart, repeat on two profiles. Record folder installation, store installation and update separately. If it fails, record the missing APIs and compare the Chromium candidates before locking the engine. |
| M1 — Core and build | A minimal Rust workspace, the CLI, versioned storage, profiles, shortcuts and CI caches. | Run the tests without a GUI. Repeat after a restart, two simultaneous requests and a simulated write failure. State is saved atomically, a migration keeps IDs, profile data is separate. Prove that a docs-only PR skips compilation and a warm run uses the cache. |
| M2 — Contract and SDK | Schemas, the SDK, the dispatcher, the transport and independent client examples. | Send identical fixtures through the SDK and HTTP. Compare results, errors, permissions and events. Test revoke, navigating to another origin and a dropped subscription. Run the examples against the packed SDK package. |
| M3 — Shell and customization | Two local packages from the same checkout, with different configuration and assets. | A reviewer follows the README on a clean checkout. The standard shell opens a URL right away. The custom shell can add a server, save a shortcut, set an icon and fullscreen through the SDK. Compare the core commit of both builds and run the UI/UX tests of section 15. |
| M4 — Additional capabilities | A native panel adapter, recipes, badges, notifications, sound, extensions. | Repeat the Slack, WA, VS Code, Explorer and LastPass cases in their sections. Tell a fixture pass apart from a real product pass. Partial results are shown in capabilities per backend. |
| M5 — Packages and acceptance | A candidate installer for each platform, checksums, smoke evidence and the Actions usage report. | Install on a clean system. Test a URL, two profiles, a shortcut, fullscreen and an API client. Re-test the platform support that is claimed. Match the checksums of the downloads from the published GitHub Release. |

**Evidence format for every result:** case ID, commit SHA, target triple, OS and runtime version, application/extension version, command or steps, expected result, actual result, status PASS/FAIL/BLOCKED/UNTESTED and the location of the evidence. Visual evidence uses test accounts and data. For notifications, record the event and the audio so one message can be checked against one banner/one sound. Give the status BLOCKED when a test account or desktop is not available. The evaluator repeats at least one happy path and one failing case per stage on the commit that was handed over.

**Runtime performance:** on a reference machine whose specification is recorded, measure 10 process launches until the URL field accepts input, and separate the first startup after installation. Report the median and the maximum, the total RAM at idle and with two profiles active. Repeat the measurement with the same local page so the network does not affect the comparison. The initial target is a warm startup median ≤2 seconds. If the result exceeds the target, list the per-stage measurements and the fixes that were tried.

**Evaluation decision:** the core and the custom kit are acceptable after M1–M3 pass. A compatibility claim for a specific product needs M4 on the OS that is named. Public distribution needs the M5 package evidence. Keep the limitations together with the reproduction steps and check them again at the next release.

## 15. Design and acceptance of the built-in launcher UI/UX

**Visual direction.** Give the largest space to the web page in use. Use one compact toolbar with navigation on the left, a flexible address field in the middle, then the profile and the menu on the right. Use the system font, icons with a consistent stroke weight, one accent color for the primary action, and a spacing scale of 4/8/12/16/24 px. Keep color, spacing, radius and typography as tokens in the shell so variant makers can replace them. Follow the OS light/dark theme. Keep both the original icons and custom icons so an app is easy to recognize in both themes.

| State | What the user sees and feels |
|---|---|
| Just opened the launcher | Focus is right in the address field. Paste a URL and press Enter to open it. Advanced settings are in the menu. When shortcuts already exist, show the saved icons and names on the start page. |
| Saving a server | The Save shortcut action uses the active URL and profile. The name is pre-filled and can be edited. The icon and the fullscreen preference are optional. After saving, the shortcut can be clicked right away and is found again after a restart. |
| Using many applications | The example shell puts the dock on one side. Mark the active application with a shape and give messages a separate badge. When space runs out, provide an overflow that is reachable by keyboard. The full name and the profile appear when an icon gets hover or focus. A custom dashboard may draw its own dock and use a compact mode so the web area does not contain two docks. |
| A DM arrives while typing | The banner follows the preference, does not take focus and does not shift the panel. Clicking the banner goes to the conversation in the right profile. Dismissing the banner returns the user to the work they were doing. |
| A URL fails to load | Keep the typed address, explain the failure briefly, and show a Retry action. Loading gives immediate feedback. A narrow window still provides the URL field and the menu. |
| Fullscreen and dialogs | Provide an exit action that can be found by mouse and keyboard. Dialog focus starts on the relevant control and returns to its trigger when the dialog closes. |

**M3 test.** From a clean install, the evaluator must be able to open the web with the keyboard, save a shortcut, and open it again after a restart without reading the README. Test Tab/Shift+Tab navigation, Enter, visible focus, accessible names for icon buttons, state differences other than color, text that is readable in both themes, and the OS reduced-motion preference. Test a local fixture with 20 shortcuts, long names, and two profiles that use similar Slack icons. At 800×600 and 1440×900 and a 150% desktop scale, check that the toolbar, menu, overflow and banner do not cover important controls. Run the banner test with a fixture at M3 and repeat it with real Slack at M4.

**Evaluation evidence.** Include screenshots of the shell from the actual build for the start page, a saved shortcut, a dense dock with badges, and a load failure. Record one short flow from typing in a panel to an incoming notification to prove that focus stays in place. State the SHA, OS, theme, size and scale. Take local evidence or evidence from a scheduled platform-check. Designing and testing the shell does not add a routine CI workflow.

## 16. DockPanda codebase standards

**Toolchain and dependency versions.** At bootstrap and before making a release candidate, check the latest stable versions of Rust, Node.js LTS, Tauri/Wry, direct Rust and npm dependencies, GitHub Actions, and the WebView runtimes available on the target OSes. Use the latest compatible stable versions and run the tests on the chosen versions. Pin Rust explicitly in rust-toolchain.toml and use the same pin in CI. Commit Cargo.lock and the npm lockfile. Use locked installs in CI so the built versions are the ones that were tested. If the latest version fails on a required target, document the held-back version, the affected targets, the test results and the compatibility reason. Use tested dependency PRs into develop and include their changes in the next release batch.


Use **DockPanda** as the official product name and **dockpanda** for the executable name and the crate prefix. The public package name of the SDK is configured according to the namespace that is owned at publication time. Derived projects can replace their product identity through configuration.

| Location | Responsible for |
|---|---|
| crates/dockpanda-core | The domain model, commands, events and permission rules. Dependencies on desktop toolkits, HTTP and operating system APIs live only in their own adapters. |
| crates/dockpanda-host | The desktop entry point, lifecycle, storage and adapter assembly. Separate the per-OS backends into modules when behavior differs. |
| crates/dockpanda-api | The HTTP and bridge adapter to the same dispatcher. Translate domain errors into public responses at the transport boundary. |
| contracts/, sdk/, shells/default/, examples/ | Cross-language schemas, the typed SDK, the built-in UI, example shells and recipes. Contract tests run the same fixtures against HTTP and the SDK. |
| xtask/, docs/, .github/workflows/ | The dev/build CLI, user/developer guides and CI orchestration. Local commands and CI use the same build logic. |

**Rules for change.** Start with a cohesive module. Extract a new crate when there is a dependency boundary or a separate testing need. Avoid a utils module that holds domain logic. Separate stored models, temporary native handles and data sent through the API. Error types carry the operation context and IDs that are safe for logs. Provide regression tests for changes to the contract, permissions, persistent data or event order. Run rustfmt, clippy and the related tests before a PR.

**Comments as part of the implementation.** Use Rustdoc on the public API to explain behavior, error conditions, side effects and examples where needed. Add local comments for decisions that are hard to infer from the code, such as event order after a commit, UI thread affinity, DPI conversion, or sound deduplication. For every unsafe block, write a SAFETY comment that names the concrete invariant and who upholds it. Use TSDoc for SDK behavior that is visible to consumers. When behavior changes, revise the comments and tests in the same PR. A reviewer asks for simplification if a comment only repeats the function name.

**Documents required from bootstrap.** README.md provides a quick start for users and developers. AGENTS.md at the root records the module map, the dependency direction, the build/test commands per area, the definition of done, the change boundaries and the release procedure. CONTRIBUTING.md contains an example PR, the comment standard and how to add an adapter. docs/architecture.md explains the journey of one command from the SDK to the core and the event back. CHANGELOG.md has an Unreleased section and a dated version history. CI updates Unreleased after a merge to develop according to section 17.1. Derived documents are needed only if a directory has different rules.

## 17. Releases per batch through master

Feature and fix PRs go into `develop`. While VERSION stays the same, CI tests the changes and updates Unreleased. When a batch is ready, a maintainer raises VERSION on develop. The workflow locks the develop SHA at that bump as the Develop-Head. Changes that arrive after it wait for the next batch.

A bot creates a promotion branch from the latest master, applies the combined changes since the previous release's Develop-Head, then opens one PR `release: v<VERSION>` to master. The PR lists the start and end SHAs and the list of source PRs. Use a squash merge so master grows by exactly one commit per version. Keep the Develop-Head in that commit message. Check master-only changes when applying the batch and stop the promotion if there is a conflict. A retry uses the same PR and makes sure the previous batch has finished.

After the squash lands on master, the workflow automatically opens one PR master → release for that version commit. The candidate build runs on this PR. After the checks pass and the PR is merged according to the repo rules, the workflow verifies the artifacts, tags and publishes a GitHub Release. Serialize version promotion until publishing is done so the PR master → release keeps pointing at the right batch.

1. **One source of version.** The VERSION file holds the version without a v prefix. xtask validates SemVer and injects the same version into the staging build of the Cargo workspace, the related lockfiles, the installer metadata, the SDK and the --version output. Source manifests that need a static number use an automatic synchronization process that can be tested. The workflow freezes the notes for the released SHA according to section 17.1. An operator only needs to raise VERSION when the batch is ready.
2. **A cheap preflight.** A PR toward release has one lane of checks. Make sure the master source comes from the same repo and the Develop-Head matches the batch, VERSION is valid and higher than the release version, and the target tag is not used by a different release. A change without a VERSION bump skips the installer matrix. An ordinary PR still goes through pr-check. The release PR reuses the relevant checks without triggering the same matrix twice.
3. **Candidate build.** Check out the integration tree of the candidate merge, record the tree SHA and the PR head SHA. Run the build and smoke for each required target with the caches of section 13. Keep a manifest with the version, SHA, platform, file name, size and SHA-256 together with the artifacts. Upload them as a candidate artifact per run. The candidate build gets no publishing rights.
4. **Automatic promotion.** On a push to release, match the version, the merged tree, and a successful candidate workflow from a trusted repo. Promote only the artifacts that match and pass the checksum and target completeness checks. If the candidate has expired or the tree differs, automatically build a replacement candidate from the merge SHA, then continue. Create the tag v<VERSION> on the merge SHA and publish the GitHub Release with the packages, checksums and notes. Use one workflow with dependent jobs or a direct call to a reusable workflow so the continuation does not rely on a tag event created by a bot.
5. **Retry and finish.** The failure of one target holds back the final publication. A rerun uses the successful results that still match. An existing tag on another SHA stops the promotion with a diagnosis. A tag on the right SHA or a partial draft allows a resume after the assets are verified. An identical release that is already published produces a successful no-op. The final job downloads and matches the public assets and the checksums, then lists the release URL and the result per platform.
6. **Luna acceptance test.** In a test repo, prove a valid bump, a PR without a bump, an updated PR, one target failing and then a retry, a stale candidate, and a repeated promotion. The evaluator checks the Actions timeline: the PR starts the build, a matching merge uses the old artifacts, the downloaded --version equals VERSION, and the release is complete without a manual tag or publish.

Test the batch with three feature PRs on develop. Before the bump, make sure the number of promotion PRs and new tags is zero. After the bump and a retry, make sure there is one batch PR to master, the master history grows by one commit, and one PR master → release produces one version. Add a fourth feature after the bump and make sure it is only recorded in the next version.

The Wick flow example for v1.20.1 is recorded in the [PR to master](https://github.com/yogasw/wick/pull/1457) and the [follow-up PR to release](https://github.com/yogasw/wick/pull/1458).

Trigger pattern reference: [the Wick release workflow](https://github.com/yogasw/wick/blob/release/.github/workflows/release.yml). DockPanda's package and test rules follow sections 13 and 17.

### 17.1 Automatic changelog after a merge and the GitHub Releases page

- Every push to develop triggers a reconciliation of Unreleased from the Develop-Head recorded for the last published version (exclusive) up to the target develop SHA (inclusive). For the first release, start from the beginning of history. Link commits to merged PRs, including merge commits, squash and rebase. Use the PR number as the identity of an entry. Include direct commits with their SHA if they are not tied to a PR. Ignore promotion merges and the bot's changelog maintenance changes.
- Gemini summarizes the impact of the changes in English based on the PR title, description, labels and the relevant commit subjects. The generator attaches the PR or commit link from Git and checks that every entry has a source. If Gemini fails, the quota runs out, or the output does not pass validation, use the PR title or commit subject as the note. The Gemini key is stored in GitHub Actions Secrets and used only by jobs on a trusted branch.
- The bot updates one maintenance PR for CHANGELOG.md and enables auto-merge according to the repo rules. Recompute from the latest history when several merges land close together. Keep the summary per identity and source revision so a retry produces consistent notes.
- At promotion, compute the final list from the previous version's Develop-Head to the locked Develop-Head of the batch so all source PRs are covered even while the maintenance PR is still open. Freeze the Markdown per tag and use the same text for the dated version section of CHANGELOG.md and the GitHub Releases page. The page shows the version, the date, the changes with their source links, a comparison link when a previous tag exists, the installer for each platform and the checksums. Later merges go into the next Unreleased.
- Acceptance test with an ordinary merge, squash, rebase, a direct commit, two merges close together and a Gemini failure. Repeat the job, then match the list of PRs and SHAs in the release range with the entries in both places. Every change is covered once, the links point to the source, and a retry produces the same content.
