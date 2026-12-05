# Changelog

## Unreleased

- The update adds new fullscreen, badge, notification, and capability events, shared contract fixtures for the API and SDK, and browser UX tests for the shell in CI. ([#39](https://github.com/yogasw/DockPanda/pull/39))
- CI: startup/memory measurements, cold vs warm cache workflow, Android emulator test ([#34](https://github.com/yogasw/DockPanda/pull/34))
- DockPanda added a new connection flow using Allow and Deny prompts, updated the dashboard and SDK to handle these grants, and translated the launcher plan into English. ([#35](https://github.com/yogasw/DockPanda/pull/35))
- docs: mark released tasks done ([#32](https://github.com/yogasw/DockPanda/pull/32))
- The update introduces a new app-first shell featuring an app rail, per-app profiles, a menu, hidden address bars, desktop shortcuts, and update management in the About section. ([#29](https://github.com/yogasw/DockPanda/pull/29))
- The repository now exclusively uses English for its text, and the changelog bot automatically merges its own changelog updates. ([#28](https://github.com/yogasw/DockPanda/pull/28))
- To prevent HTTP 429 errors on runners, a Gradle init script was added for continuous integration to prioritize Google's Maven Central mirror for all builds. ([#26](https://github.com/yogasw/DockPanda/pull/26))
- The documentation updates include a live landing app mock, a new agent skill with an llms.txt file, and support for installing the SDK directly from the GitHub Release tarball without an npm account. ([#24](https://github.com/yogasw/DockPanda/pull/24))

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

