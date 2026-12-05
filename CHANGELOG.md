# Changelog

## Unreleased

- The software version was increased to 0.4.0 and the task status page was updated. ([#43](https://github.com/yogasw/DockPanda/pull/43))
- The update adds window controls, tray icon options, launcher settings, a desktop shortcut endpoint, new SDK methods, and a window state event. ([#41](https://github.com/yogasw/DockPanda/pull/41))
- This change adds native app panels for Windows by introducing new API endpoints, window listing and embedding capabilities, shortcuts, SDK methods, a Desktop app tab, and OpenAPI documentation. ([#38](https://github.com/yogasw/DockPanda/pull/38))
- The update adds new fullscreen, badge, notification, and capability events, shared contract fixtures, and automated browser UX tests for the shell. ([#39](https://github.com/yogasw/DockPanda/pull/39))
- CI: startup/memory measurements, cold vs warm cache workflow, Android emulator test ([#34](https://github.com/yogasw/DockPanda/pull/34))
- DockPanda introduced a new connection and grant management system featuring Allow and Deny prompts, an updated user interface, and an SDK method to handle app connections without copying tokens. ([#35](https://github.com/yogasw/DockPanda/pull/35))
- The tasks page now links the evidence to show that pairing, deep links, batch releases, Pages, Gemini notes, and the release APK are shipped. ([#32](https://github.com/yogasw/DockPanda/pull/32))
- The application update introduces a new app-first shell featuring an app rail, customizable profiles, a hidden address bar, desktop shortcuts, and update management capabilities. ([#29](https://github.com/yogasw/DockPanda/pull/29))
- The repository now uses exclusively English text, translates changelog entries, and allows the changelog bot to automatically merge its own pull requests for the changelog. ([#28](https://github.com/yogasw/DockPanda/pull/28))
- To prevent HTTP 429 errors on runners, a CI-only Gradle init script now prioritizes Google's Maven Central mirror for all builds. ([#26](https://github.com/yogasw/DockPanda/pull/26))
- The update introduces a live landing page mock, a new agent skill with an llms.txt file, and the ability to install the SDK directly from the GitHub Release tarball without using npm. ([#24](https://github.com/yogasw/DockPanda/pull/24))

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

