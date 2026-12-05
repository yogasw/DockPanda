# Changelog

## Unreleased

- The update introduces native app panels on Windows by adding new endpoints, window listing and embedding capabilities, shortcuts, SDK methods, a desktop app tab, and OpenAPI documentation. ([#38](https://github.com/yogasw/DockPanda/pull/38))
- Events, shared fixtures and shell UX tests ([#39](https://github.com/yogasw/DockPanda/pull/39))
- The change adds startup and RAM measurements, a cache comparison workflow, an Android emulator test, and related documentation to the CI pipeline. ([#34](https://github.com/yogasw/DockPanda/pull/34))
- DockPanda introduced a new connection and grant system featuring allow and deny prompts, a connected apps management interface, SDK integration, and English documentation. ([#35](https://github.com/yogasw/DockPanda/pull/35))
- Several features and the release APK have shipped, and the tasks page now links the evidence. ([#32](https://github.com/yogasw/DockPanda/pull/32))
- An app-first shell update adds an app rail, custom profiles, a hidden address bar, desktop shortcuts, update options in the About menu, and platform-specific fixes for Windows and mobile. ([#29](https://github.com/yogasw/DockPanda/pull/29))
- chore: English-only repository text and auto-merged changelog ([#28](https://github.com/yogasw/DockPanda/pull/28))
- To prevent HTTP 429 errors on runners, a CI-only Gradle init script was added to prioritize Google's Maven Central mirror for all builds. ([#26](https://github.com/yogasw/DockPanda/pull/26))
- The update launches a live landing page mock, adds a new agent skill along with an llms.txt file, and enables SDK installation directly from the GitHub release tarball without requiring an npm account. ([#24](https://github.com/yogasw/DockPanda/pull/24))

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

