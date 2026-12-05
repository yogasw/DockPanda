# Changelog

## Unreleased

- chore: bump version to 0.4.5 ([f137995](https://github.com/yogasw/DockPanda/commit/f1379951bb62a6e691dae6d1077de40cbcba6657))
- style(core): collapse a nested condition flagged by clippy ([ca13369](https://github.com/yogasw/DockPanda/commit/ca13369d1d6a11df0d2554b6586118b5e3142187))
- feat(shell): per-app profiles; the header profile is the main window's only ([2f3ab35](https://github.com/yogasw/DockPanda/commit/2f3ab35d1bc329aa121cfd10b67a4742abbce84d))
- docs: per-app profiles in the guide, API and SDK reference ([b26d83a](https://github.com/yogasw/DockPanda/commit/b26d83a9b340e46fd6e31ef87d115a359e84e34d))
- feat(host): open an app in a chosen profile; one live window per app and profile ([e943f2d](https://github.com/yogasw/DockPanda/commit/e943f2d536a4420b6a645b237cfb543229ccb8d6))
- feat(sdk): per-app profile calls and a contract fixture ([1c04e17](https://github.com/yogasw/DockPanda/commit/1c04e174e7c8fa1341084ed32cb1de81c79b0929))
- feat(api): per-app profiles: add, remove and open with a chosen one ([c3efce3](https://github.com/yogasw/DockPanda/commit/c3efce3157d7288bbc6888f0f0cdde9c9297839a))
- feat(core): per-app profile lists with migration on read ([d852a85](https://github.com/yogasw/DockPanda/commit/d852a85e31cd3e7db0b3a5d8154a120cef75feba))
- docs: installed apps API, scopes and a launch guide ([d6a24af](https://github.com/yogasw/DockPanda/commit/d6a24af15f5f0074b96cd9920d138be77a3eb176))
- feat(shell): show requested scopes on the connect card; hold bridge pages to grant scopes ([b248734](https://github.com/yogasw/DockPanda/commit/b248734f096d9de327b986a927bfe98cbe84ca2c))
- feat(sdk): installedApps client, connect scopes and a contract fixture ([9de2df7](https://github.com/yogasw/DockPanda/commit/9de2df73c8a19110f3631e112a54e5c55aa93d13))
- feat(api): list and launch installed apps behind an apps.launch scope ([6d817e3](https://github.com/yogasw/DockPanda/commit/6d817e32804d0be3ab8cba85e502aa4d3d4ca60f))
- feat(core): installed app catalog and permission scopes for grants ([dcfa7d8](https://github.com/yogasw/DockPanda/commit/dcfa7d83d3e5e162b66bb813d3876bbb5134bab4))
- Release notes now include instructions on how to bypass macOS Gatekeeper to open the application. ([#97](https://github.com/yogasw/DockPanda/pull/97))

## v0.4.4 (2026-12-05)

- This change bumps the version to 0 ([#93](https://github.com/yogasw/DockPanda/pull/93))
- The macOS app bundle ([#92](https://github.com/yogasw/DockPanda/pull/92))

[Compare changes](https://github.com/yogasw/DockPanda/compare/v0.4.3...v0.4.4)

### Opening DockPanda on macOS

The app is signed ad hoc and not notarized, so macOS may say it is damaged or from an unidentified developer. After moving it to Applications, run once:

```sh
xattr -d com.apple.quarantine /Applications/DockPanda.app
```

See the [install guide](https://yogasw.github.io/DockPanda/guide/install#macos-says-the-app-is-damaged).

## v0.4.3 (2026-12-05)

- The software version was updated to 0.4.3 to include a custom title bar, edge reveal, a default pinch zoom, menu inset, and manifest editor autosave. ([#86](https://github.com/yogasw/DockPanda/pull/86))
- The shell's manifest edit dialog now features autosave functionality and an improved JSON editor with better formatting, auto-completion, and keyboard navigation. ([#85](https://github.com/yogasw/DockPanda/pull/85))
- Windows now features a custom title bar and new settings to hide window controls and panel icons, with F11 acting as an escape hatch to restore all hidden interface elements. ([#83](https://github.com/yogasw/DockPanda/pull/83))
- feat(shell): correct panel offset and edge reveal for auto-hidden bars ([#81](https://github.com/yogasw/DockPanda/pull/81))
- Page pinch zoom and several display settings now default to enabled, and a reset zoom menu option has been added. ([#79](https://github.com/yogasw/DockPanda/pull/79))
- Opening the menu now shrinks the active app page instead of hiding it, and the settings menu has been reorganized into a cleaner layout. ([#77](https://github.com/yogasw/DockPanda/pull/77))

[Compare changes](https://github.com/yogasw/DockPanda/compare/v0.4.2...v0.4.3)

### Opening DockPanda on macOS

The app is signed ad hoc and not notarized, so macOS may say it is damaged or from an unidentified developer. After moving it to Applications, run once:

```sh
xattr -d com.apple.quarantine /Applications/DockPanda.app
```

See the [install guide](https://yogasw.github.io/DockPanda/guide/install#macos-says-the-app-is-damaged).

## v0.4.2 (2026-12-05)

- The project's version was bumped to 0.4.2 for a batch release that includes updates to the theme, manifest, zoom, and DevTools. ([#72](https://github.com/yogasw/DockPanda/pull/72))
- feat: app manifest, schema-driven form, editor autocomplete ([#70](https://github.com/yogasw/DockPanda/pull/70))
- The update turns off the WebView2 zoom control in page panels on Windows so that pinch and wheel gestures reach the page instead of zooming the panel. ([#68](https://github.com/yogasw/DockPanda/pull/68))
- Connected web apps can now dynamically customize the entire look, mode, and custom CSS of the DockPanda shell at runtime using new API endpoints, SDK methods, and UI controls. ([#63](https://github.com/yogasw/DockPanda/pull/63))

[Compare changes](https://github.com/yogasw/DockPanda/compare/v0.4.1...v0.4.2)


## v0.4.1 (2026-12-05)

- The version is bumped to 0.4.1 to include a menu exit item, fullscreen toggle, and shell cleanup. ([#59](https://github.com/yogasw/DockPanda/pull/59))
- An exit option was added to the desktop menu, and the fullscreen setting now displays its current on or off status. ([#58](https://github.com/yogasw/DockPanda/pull/58))
- fix(shell): profile switch in the menu, tidy rail tiles and header ([#56](https://github.com/yogasw/DockPanda/pull/56))
- The continuous integration system now runs only the specific checks that are affected by the changed files, with different rule sets applied to documentation, workflow files, scripts, SDKs, tests, and other changes. ([#51](https://github.com/yogasw/DockPanda/pull/51))
- The continuous integration process now automatically merges release pull requests, including promoting versions to master, syncing master to release, and updating the main branch. ([#49](https://github.com/yogasw/DockPanda/pull/49))
- The continuous integration configuration was updated to cache Playwright browsers, Gradle downloads, and npm packages using a specific version of the cache action. ([#47](https://github.com/yogasw/DockPanda/pull/47))

[Compare changes](https://github.com/yogasw/DockPanda/compare/v0.4.0...v0.4.1)


## v0.4.0 (2026-12-05)

- The project's version was bumped to 0.4.0 and the task status page was updated. ([#43](https://github.com/yogasw/DockPanda/pull/43))
- The update adds settings and controls for window management, tray icons, launching, desktop shortcuts, and related SDK methods and events. ([#41](https://github.com/yogasw/DockPanda/pull/41))
- Native app panels on Windows are now supported through new API endpoints, window listing and embedding capabilities, shortcuts, SDK methods, a desktop app tab, and OpenAPI documentation. ([#38](https://github.com/yogasw/DockPanda/pull/38))
- The update introduces fullscreen, badge, notification, and capability events, shared contract fixtures for the API and SDK, and automated browser UX tests for the shell in CI. ([#39](https://github.com/yogasw/DockPanda/pull/39))
- CI: startup/memory measurements, cold vs warm cache workflow, Android emulator test ([#34](https://github.com/yogasw/DockPanda/pull/34))
- Connect a site or app with Allow / Deny (no token copying), SDK DockPanda.connect(), plan in English ([#35](https://github.com/yogasw/DockPanda/pull/35))
- docs: mark released tasks done ([#32](https://github.com/yogasw/DockPanda/pull/32))
- The update introduces an app-first shell with a dedicated app rail, customizable per-app profiles, a menu system, hidden address bars, desktop shortcuts, and enhanced update and window navigation features. ([#29](https://github.com/yogasw/DockPanda/pull/29))
- chore: English-only repository text and auto-merged changelog ([#28](https://github.com/yogasw/DockPanda/pull/28))
- ci: Android Gradle from a Maven Central mirror ([#26](https://github.com/yogasw/DockPanda/pull/26))
- The update adds a live landing page mock, a new agent skill with an llms.txt file, and the ability to install the SDK directly from a GitHub Release tarball without using npm. ([#24](https://github.com/yogasw/DockPanda/pull/24))

[Compare changes](https://github.com/yogasw/DockPanda/compare/v0.3.0...v0.4.0)


## v0.3.0 (2026-12-04)

- Version 0.3.0: install sites as apps, in-app updater, APK in releases, build-targets file and optional secrets. ([#21](https://github.com/yogasw/DockPanda/pull/21))
- An in-app updater checks GitHub Releases daily or on demand, downloads the installer for the platform, verifies its SHA-256 checksum and installs it. ([#19](https://github.com/yogasw/DockPanda/pull/19))
- CI: build targets file, APK in releases, optional secrets ([#17](https://github.com/yogasw/DockPanda/pull/17))
- Sites can be installed as standalone apps using their manifest, icon and an optional profile of their own. ([#15](https://github.com/yogasw/DockPanda/pull/15))

[Compare changes](https://github.com/yogasw/DockPanda/compare/v0.2.0...v0.3.0)

## v0.2.0 (2026-12-04)

- chore: release 0.2.0 ([#12](https://github.com/yogasw/DockPanda/pull/12))
- In-app browser API: tabs, navigation, new windows, dashboard bridge ([#10](https://github.com/yogasw/DockPanda/pull/10))

[Bandingkan perubahan](https://github.com/yogasw/DockPanda/compare/v0.1.1...v0.2.0)


## v0.1.1 (2026-12-04)

- fix: checksum only shipped Linux packages (0.1.1) ([#6](https://github.com/yogasw/DockPanda/pull/6))
- DockPanda launcher 0.1.0 ([#2](https://github.com/yogasw/DockPanda/pull/2))

