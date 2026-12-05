# Changelog

## Unreleased

- The version is updated to 0.4.1 to include a menu exit item, fullscreen toggle, and shell cleanup. ([#59](https://github.com/yogasw/DockPanda/pull/59))
- An exit option was added to the desktop menu, and the fullscreen menu item now indicates whether it is turned on or off. ([#58](https://github.com/yogasw/DockPanda/pull/58))
- The profile switch was moved into the three-dot menu and the rail tiles were updated to a uniform size. ([#56](https://github.com/yogasw/DockPanda/pull/56))
- Continuous integration checks are now scoped to run only the platform builds, verification tests, or YAML parsers that are affected by the specific files changed in a commit. ([#51](https://github.com/yogasw/DockPanda/pull/51))
- Continuous integration now automatically merges release pull requests, synchronizes branches, and maintains the development head after builds and checks. ([#49](https://github.com/yogasw/DockPanda/pull/49))
- The continuous integration process now caches Playwright browsers in the verify job, Gradle downloads and npm packages in the Android jobs, and uses the v6.1.0 commit for the cache action. ([#47](https://github.com/yogasw/DockPanda/pull/47))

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

