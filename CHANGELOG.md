# Changelog

## Unreleased

- The tasks page now links the evidence because features including pairing, deep links, batch releases, Pages, Gemini notes, and the release APK have been shipped. ([#32](https://github.com/yogasw/DockPanda/pull/32))
- This update introduces an app-first shell featuring a dedicated app rail, per-app profiles and menus, hidden address bars, desktop shortcuts, enhanced update options, and improved touch and mobile navigation. ([#29](https://github.com/yogasw/DockPanda/pull/29))
- The repository standardized its text to English, updated release-note summaries and changelog entries accordingly, and configured the changelog bot to automatically merge its own pull requests. ([#28](https://github.com/yogasw/DockPanda/pull/28))
- To fix HTTP 429 errors from Maven Central, CI runners now use a Gradle init script to prioritize Google's Maven Central mirror for all builds. ([#26](https://github.com/yogasw/DockPanda/pull/26))
- Documentation updates include a live landing page mock, a new agent skill, and instructions for installing the SDK directly from the GitHub Release tarball without using npm. ([#24](https://github.com/yogasw/DockPanda/pull/24))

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

