# Changelog

## Unreleased

- The CI process now automatically merges release pull requests, synchronizes branches, and maintains the Develop-Head. ([#49](https://github.com/yogasw/DockPanda/pull/49))
- The continuous integration process now caches Playwright browsers in the verify job, Gradle downloads and npm in the Android jobs, and uses a cache action pinned to the v6.1.0 commit. ([#47](https://github.com/yogasw/DockPanda/pull/47))
- The project version was increased to 0.4.0 and the task status page was updated. ([#43](https://github.com/yogasw/DockPanda/pull/43))
- The update adds window controls, tray and launcher settings, desktop shortcut endpoints, SDK methods, and a window state event. ([#41](https://github.com/yogasw/DockPanda/pull/41))
- The update introduces native app panels on Windows along with new SDK methods, shortcuts, window listing, and OpenAPI documentation. ([#38](https://github.com/yogasw/DockPanda/pull/38))
- The update adds new fullscreen, badge, notification, and capability events, shared contract fixtures for the API and SDK, and automated browser UX tests for the shell in CI. ([#39](https://github.com/yogasw/DockPanda/pull/39))
- The update adds scripts ([#34](https://github.com/yogasw/DockPanda/pull/34))
- The update introduces an SDK method, backend endpoints, and dashboard controls that allow users to connect sites and apps using an Allow or Deny prompt instead of copying tokens. ([#35](https://github.com/yogasw/DockPanda/pull/35))
- Several features including pairing, deep links, and Gemini notes have been shipped, and the tasks page now links the evidence to mark them as done. ([#32](https://github.com/yogasw/DockPanda/pull/32))
- App-first shell: app rail, per-app profile, menu, hidden address bar, desktop shortcuts, About with updates ([#29](https://github.com/yogasw/DockPanda/pull/29))
- The repository updated all text to English, translated changelog entries, and configured the changelog bot to automatically merge its own pull requests. ([#28](https://github.com/yogasw/DockPanda/pull/28))
- A CI-only Gradle initialization script now ([#26](https://github.com/yogasw/DockPanda/pull/26))
- The documentation update introduces a live landing page mock, a new agent skill with an llms.txt file, and a method to install the SDK directly from the GitHub Release tarball without an npm account. ([#24](https://github.com/yogasw/DockPanda/pull/24))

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

