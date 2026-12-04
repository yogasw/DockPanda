# Changelog

## Unreleased

- CI resolves Android Gradle dependencies from Google's Maven Central mirror first, which stops the HTTP 429 failures from the main repository. ([#26](https://github.com/yogasw/DockPanda/pull/26))
- The landing page app mock is animated, an agent skill and llms.txt are added, and the SDK installs straight from the GitHub Release tarball without an npm account. ([#24](https://github.com/yogasw/DockPanda/pull/24))
- Version 0.3.0: install sites as apps, in-app updater, APK in releases, build-targets file and optional secrets. ([#21](https://github.com/yogasw/DockPanda/pull/21))
- An in-app updater checks GitHub Releases, downloads the installer for the platform and verifies it against the release checksums. ([#19](https://github.com/yogasw/DockPanda/pull/19))
- CI: build targets file, APK in releases, optional secrets ([#17](https://github.com/yogasw/DockPanda/pull/17))
- Sites can be installed as standalone apps using their manifest, icon and an optional profile of their own, with SDK and docs updates. ([#15](https://github.com/yogasw/DockPanda/pull/15))

## v0.2.0 (2026-12-04)

- chore: release 0.2.0 ([#12](https://github.com/yogasw/DockPanda/pull/12))
- In-app browser API: tabs, navigation, new windows, dashboard bridge ([#10](https://github.com/yogasw/DockPanda/pull/10))

[Compare changes](https://github.com/yogasw/DockPanda/compare/v0.1.1...v0.2.0)


## v0.1.1 (2026-12-04)

- fix: checksum only shipped Linux packages (0.1.1) ([#6](https://github.com/yogasw/DockPanda/pull/6))
- DockPanda launcher 0.1.0 ([#2](https://github.com/yogasw/DockPanda/pull/2))

