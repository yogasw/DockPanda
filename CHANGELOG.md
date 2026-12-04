# Changelog

## Unreleased

- CI: startup/memory measurements, cold vs warm cache workflow, Android emulator test ([#34](https://github.com/yogasw/DockPanda/pull/34))
- The update introduces a new Allow and Deny connection flow using the DockPanda SDK and shell interface, replacing the paired-website list with managed grants and translating the launcher plan into English. ([#35](https://github.com/yogasw/DockPanda/pull/35))
- Released tasks, including pairing, deep links, batch releases, Pages, Gemini notes, and the release APK, have been marked as done with links to their evidence on the tasks page. ([#32](https://github.com/yogasw/DockPanda/pull/32))
- App-first shell: app rail, per-app profile, menu, hidden address bar, desktop shortcuts, About with updates ([#29](https://github.com/yogasw/DockPanda/pull/29))
- The repository text is now strictly in English, release notes and changelog entries are generated or translated into English, and the changelog bot automatically merges its own PRs that update CHANGELOG.md. ([#28](https://github.com/yogasw/DockPanda/pull/28))
- To prevent HTTP 429 errors from the original repository on runners, Android Gradle builds in CI now use Google's Maven Central mirror first via an init script. ([#26](https://github.com/yogasw/DockPanda/pull/26))
- Documentation updates include a live landing app mock, a new agent skill and llms.txt file, and the ability to install the SDK directly from the GitHub Release tarball without an npm account. ([#24](https://github.com/yogasw/DockPanda/pull/24))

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

