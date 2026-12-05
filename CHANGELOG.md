# Changelog

## Unreleased

- The continuous integration setup was updated to cache Playwright browsers, Gradle downloads, and npm, while also pinning the cache action to the v6.1.0 commit. ([#47](https://github.com/yogasw/DockPanda/pull/47))
- The project version has been bumped to 0.4.0 and the task status page has been updated. ([#43](https://github.com/yogasw/DockPanda/pull/43))
- This change introduces new settings, SDK methods, and events for managing window controls, system tray behavior, and launcher options. ([#41](https://github.com/yogasw/DockPanda/pull/41))
- The update introduces native app panels on Windows by adding new API endpoints, window listing and embedding capabilities, shortcuts, SDK methods, a desktop app tab, and OpenAPI documentation. ([#38](https://github.com/yogasw/DockPanda/pull/38))
- The update adds various events, contract fixtures for the API and SDK, and browser user experience tests for the shell in CI. ([#39](https://github.com/yogasw/DockPanda/pull/39))
- CI: startup/memory measurements, cold vs warm cache workflow, Android emulator test ([#34](https://github.com/yogasw/DockPanda/pull/34))
- The update introduces a token-free connection method using Allow and Deny prompts, replaces paired websites with grants, adds management features to the shell and SDK, and translates the launcher plan into English. ([#35](https://github.com/yogasw/DockPanda/pull/35))
- Shipped tasks including pairing, deep links, batch releases, Pages, Gemini notes, and the release APK are now marked as done on the tasks page with linked evidence. ([#32](https://github.com/yogasw/DockPanda/pull/32))
- The app has been updated to feature an app-first shell with an app rail, per-app profiles, a menu, hidden address bars, desktop shortcuts, and enhanced update and window controls. ([#29](https://github.com/yogasw/DockPanda/pull/29))
- The repository text is now strictly in English, release notes and changelog entries are generated or translated in English, and the changelog bot automatically merges its own PRs that update CHANGELOG.md. ([#28](https://github.com/yogasw/DockPanda/pull/28))
- To fix HTTP 429 errors from the original repository, a CI-only Gradle init script now prioritizes Google's Maven Central mirror for all builds. ([#26](https://github.com/yogasw/DockPanda/pull/26))
- The update introduces a live landing page mock, adds a new agent skill and llms.txt file, and enables SDK installation directly from the GitHub release tarball without requiring an npm account. ([#24](https://github.com/yogasw/DockPanda/pull/24))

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

