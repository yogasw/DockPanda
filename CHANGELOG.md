# Changelog

## Unreleased

- The version has been bumped to 0.4.3 for the next batch release, which includes updates such as a custom title bar, edge reveal, default pinch zoom, menu inset, and manifest editor autosave. ([#86](https://github.com/yogasw/DockPanda/pull/86))
- The manifest edit dialog in the default shell now features autosave with status updates and an improved, dependency-free JSON code editor with indentation, auto-closing characters, and formatting tools. ([#85](https://github.com/yogasw/DockPanda/pull/85))
- Windows now features a custom title bar and new settings to hide window controls and panel icons, supported by escape hatches like the F11 key. ([#83](https://github.com/yogasw/DockPanda/pull/83))
- The shell now accurately measures chrome elements and handles edge-reveal interactions so that app panels no longer get clipped on fractionally scaled displays and properly follow auto-hidden bars. ([#81](https://github.com/yogasw/DockPanda/pull/81))
- Page pinch zoom is now enabled by default through a new manifest key, and several display settings also default to true. ([#79](https://github.com/yogasw/DockPanda/pull/79))
- Opening the three-dot menu now shrinks the active app page instead of hiding it, and the menu itself has been reorganized and redesigned. ([#77](https://github.com/yogasw/DockPanda/pull/77))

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

