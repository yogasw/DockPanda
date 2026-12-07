# Changelog

## Unreleased

- chore: bump VERSION to 0.5.10 ([7edf346](https://github.com/yogasw/DockPanda/commit/7edf346978d5ead21d30a9dffbb91121459445bc))
- The shell update fixes timing issues that caused dialog close events to steal user focus and delayed blur events to close newly opened completion lists. ([#169](https://github.com/yogasw/DockPanda/pull/169))
- chore: bump VERSION to 0.5.9 ([6b65b3a](https://github.com/yogasw/DockPanda/commit/6b65b3ac795f310b702a3716994f09b71fa27e4b))
- This change adds panel chrome options with headers and controls, along with canvas gesture operations that use placeholders during panning and zooming. ([#165](https://github.com/yogasw/DockPanda/pull/165))

## v0.5.8 (2026-12-06)

- chore: bump VERSION to 0.5.8 ([3598222](https://github.com/yogasw/DockPanda/commit/35982222cfd65cba290511c439a823977b4769be))
- New freeze and unfreeze actions have been added to panels to hide and suspend them on Windows while pausing media on macOS and Linux, preventing hidden pages from continuing to use resources. ([#160](https://github.com/yogasw/DockPanda/pull/160))

[Compare changes](https://github.com/yogasw/DockPanda/compare/v0.5.7...v0.5.8)

### Opening DockPanda on macOS

The app is signed ad hoc and not notarized, so macOS may say it is damaged or from an unidentified developer. After moving it to Applications, run once:

```sh
xattr -d com.apple.quarantine /Applications/DockPanda.app
```

See the [install guide](https://yogasw.github.io/DockPanda/guide/install#macos-says-the-app-is-damaged).


## v0.5.7 (2026-12-06)

- chore: bump VERSION to 0.5.7 ([53a4b6a](https://github.com/yogasw/DockPanda/commit/53a4b6ae02d71b5710547c11f219ff17ed3f1342))
- The dashboard layout now stays synchronized with window size and state changes, and closing a dashboard now also closes its associated panels. ([#154](https://github.com/yogasw/DockPanda/pull/154))

[Compare changes](https://github.com/yogasw/DockPanda/compare/v0.5.6...v0.5.7)

### Opening DockPanda on macOS

The app is signed ad hoc and not notarized, so macOS may say it is damaged or from an unidentified developer. After moving it to Applications, run once:

```sh
xattr -d com.apple.quarantine /Applications/DockPanda.app
```

See the [install guide](https://yogasw.github.io/DockPanda/guide/install#macos-says-the-app-is-damaged).


## v0.5.6 (2026-12-06)

- chore: bump VERSION to 0.5.6 ([3c12794](https://github.com/yogasw/DockPanda/commit/3c12794b0345d9ef486fa381411c45db8c3531c4))
- Layout items can now include an optional zoom level between 0.25 and 5 so that panels scale visually instead of reflowing their page layout. ([#149](https://github.com/yogasw/DockPanda/pull/149))

[Compare changes](https://github.com/yogasw/DockPanda/compare/v0.5.5...v0.5.6)

### Opening DockPanda on macOS

The app is signed ad hoc and not notarized, so macOS may say it is damaged or from an unidentified developer. After moving it to Applications, run once:

```sh
xattr -d com.apple.quarantine /Applications/DockPanda.app
```

See the [install guide](https://yogasw.github.io/DockPanda/guide/install#macos-says-the-app-is-damaged).


## v0.5.5 (2026-12-06)

- chore: bump VERSION to 0.5.5 ([5fd8339](https://github.com/yogasw/DockPanda/commit/5fd83399fa15a1dbec45f87b7af8f4724820d762))
- Opening the Home page or another page now correctly hides dashboard-placed panels and restores them when returning to the dashboard. ([#144](https://github.com/yogasw/DockPanda/pull/144))

[Compare changes](https://github.com/yogasw/DockPanda/compare/v0.5.4...v0.5.5)

### Opening DockPanda on macOS

The app is signed ad hoc and not notarized, so macOS may say it is damaged or from an unidentified developer. After moving it to Applications, run once:

```sh
xattr -d com.apple.quarantine /Applications/DockPanda.app
```

See the [install guide](https://yogasw.github.io/DockPanda/guide/install#macos-says-the-app-is-damaged).


## v0.5.4 (2026-12-06)

- chore: bump VERSION to 0.5.4 ([b3b01e1](https://github.com/yogasw/DockPanda/commit/b3b01e1e0e4f775a3a10e8ce33d0cb79a28ee741))
- This change ensures that pages like ([#139](https://github.com/yogasw/DockPanda/pull/139))

[Compare changes](https://github.com/yogasw/DockPanda/compare/v0.5.3...v0.5.4)

### Opening DockPanda on macOS

The app is signed ad hoc and not notarized, so macOS may say it is damaged or from an unidentified developer. After moving it to Applications, run once:

```sh
xattr -d com.apple.quarantine /Applications/DockPanda.app
```

See the [install guide](https://yogasw.github.io/DockPanda/guide/install#macos-says-the-app-is-damaged).


## v0.5.3 (2026-12-06)

- Version 0.5.3 is released to allow the shell to hear host events via Tauri capabilities and enable panels to zoom using browser keys on macOS and Linux. ([#134](https://github.com/yogasw/DockPanda/pull/134))
- Adding Tauri capability files to the desktop host grants the shell permission to listen for host events and allows panels on macOS and Linux to use zoom keys. ([#132](https://github.com/yogasw/DockPanda/pull/132))
- ci: a manual release version equal to the published one falls back to the next patch ([1a55f52](https://github.com/yogasw/DockPanda/commit/1a55f524011bcb52848f4e8a982e2e59638339df))

[Compare changes](https://github.com/yogasw/DockPanda/compare/v0.5.2...v0.5.3)

### Opening DockPanda on macOS

The app is signed ad hoc and not notarized, so macOS may say it is damaged or from an unidentified developer. After moving it to Applications, run once:

```sh
xattr -d com.apple.quarantine /Applications/DockPanda.app
```

See the [install guide](https://yogasw.github.io/DockPanda/guide/install#macos-says-the-app-is-damaged).


## v0.5.2 (2026-12-05)

- chore: bump VERSION to 0.5.2 ([c3eae33](https://github.com/yogasw/DockPanda/commit/c3eae33cce9c4b0b783158bd30bae3522783df05))
- This update wires up the Developer tools menu item to open an inspector, enables permission request notices in the shell, and ensures the devtools feature works in release builds. ([#125](https://github.com/yogasw/DockPanda/pull/125))
- This change introduces an optional release pull request checkbox and requires all Rust, SDK, UX, and target-build tests to pass before a promotion pull request is automatically squash-merged. ([#120](https://github.com/yogasw/DockPanda/pull/120))

[Compare changes](https://github.com/yogasw/DockPanda/compare/v0.5.1...v0.5.2)

### Opening DockPanda on macOS

The app is signed ad hoc and not notarized, so macOS may say it is damaged or from an unidentified developer. After moving it to Applications, run once:

```sh
xattr -d com.apple.quarantine /Applications/DockPanda.app
```

See the [install guide](https://yogasw.github.io/DockPanda/guide/install#macos-says-the-app-is-damaged).


## v0.5.1 (2026-12-05)

- chore: bump VERSION to 0.5.1 ([b4a4190](https://github.com/yogasw/DockPanda/commit/b4a41908382089cf2bd0a8bf949ff56dfc67af9e))
- A manual release action was added that allows users to initiate the merge of the develop branch into the master branch through GitHub Actions. ([#114](https://github.com/yogasw/DockPanda/pull/114))

[Compare changes](https://github.com/yogasw/DockPanda/compare/v0.5.0...v0.5.1)

### Opening DockPanda on macOS

The app is signed ad hoc and not notarized, so macOS may say it is damaged or from an unidentified developer. After moving it to Applications, run once:

```sh
xattr -d com.apple.quarantine /Applications/DockPanda.app
```

See the [install guide](https://yogasw.github.io/DockPanda/guide/install#macos-says-the-app-is-damaged).


## v0.5.0 (2026-12-05)

- Update menu order test for the Clear offline cache item ([c8d3c48](https://github.com/yogasw/DockPanda/commit/c8d3c48c253f3e5eb228a3086b26ae9204e190aa))
- chore: bump version to 0.5.0 ([3b659f1](https://github.com/yogasw/DockPanda/commit/3b659f12ee3af18a4d1c6c136195d2c45c7b68ac))
- style: rustfmt ([1d61c47](https://github.com/yogasw/DockPanda/commit/1d61c4748cbb4272d7c0b3f6086c77497ebf2eb4))
- docs: rewrite or remove examples and pages that described the old loopback API, tokens and pairing ([339cfea](https://github.com/yogasw/DockPanda/commit/339cfeaf0c495f52fbbabd70d0c3ebb4577da2e0))
- ci: startup, emulator and installer smoke no longer depend on the removed local server ([2366cde](https://github.com/yogasw/DockPanda/commit/2366cdee133046477d9a0897bcedbbc14bef32cc))
- feat(host): fill and serve an app's offline copy, with a header badge and Clear offline cache ([cdc1378](https://github.com/yogasw/DockPanda/commit/cdc1378bb7963f0c0fee7439c324e7043770ed16))
- feat(core): remember where a redirecting start page ended up ([7b82edb](https://github.com/yogasw/DockPanda/commit/7b82edb572f94be4eca113b03d9adec91ddadd7c))
- feat(api): page report of loaded files and host-side offline fill ([84126f2](https://github.com/yogasw/DockPanda/commit/84126f289c4a5462baef13f198ddb53dc63a48cc))
- feat(core): offline fill planning, copy addressing and storage rules ([6981fc4](https://github.com/yogasw/DockPanda/commit/6981fc49437b0ddb2f997571fb5b2d77945e19bf))
- feat(core): per-app offline copy switch in the manifest (window.offlineCache, default on) ([e2075d7](https://github.com/yogasw/DockPanda/commit/e2075d716acbc130e4a8000efd912f433bb0ee77))
- feat: Connecting… and offline states, SDK network state, docs for offline and the in-app SDK ([c8f829c](https://github.com/yogasw/DockPanda/commit/c8f829c5e151155a234e50287284ddb3e15d0d9b))
- feat(host): probe an app's server and report the connection state ([aa67ce4](https://github.com/yogasw/DockPanda/commit/aa67ce450f15941c6692c2cf8593303938af2d69))
- feat(api): network.get and network.changed from the host's connection state ([ec39195](https://github.com/yogasw/DockPanda/commit/ec391953cf54e8b0636b200f6b2657975acf2bc9))
- feat(core): offline cache rules and connection state ([1ed453c](https://github.com/yogasw/DockPanda/commit/1ed453cc86df32e835460d54268521c2e70c6823))
- docs(contracts): the operations description no longer mentions tokens, pairing or a server ([0088512](https://github.com/yogasw/DockPanda/commit/0088512fac65159315a38eae33494249cfccfec4))
- refactor: remove the old token, grant and pairing code ([e44c2a2](https://github.com/yogasw/DockPanda/commit/e44c2a2b173f00d893c1ac87fb63bf5faebdede1))
- feat(shell): This site toggle in the menu; single Allow / Don't allow card ([4f45f7e](https://github.com/yogasw/DockPanda/commit/4f45f7e2b14e05ca07a6ed388b38c32422e674f2))
- refactor(core,api,host): one decision per origin, asked once ([166d38b](https://github.com/yogasw/DockPanda/commit/166d38bfcc62881b42fddad76fa9222732f9b226))
- docs: describe the in-app SDK, bridge operations and Site permissions ([2edd454](https://github.com/yogasw/DockPanda/commit/2edd454687af6a2aa5e4bfad276ed11a2d47e03f))
- feat: drop the loopback server and token screens; add Site permissions ([52c8439](https://github.com/yogasw/DockPanda/commit/52c84394f4d8238c056e2cd33aec2800ee0f980c))
- feat(sdk): call the in-app bridge directly; no endpoint, token or pairing ([e001a1c](https://github.com/yogasw/DockPanda/commit/e001a1c657c955442d8bee2d1572ef94b1d8b26f))
- feat(host): inject window.dockpanda into every page and answer its calls in-process ([8f90197](https://github.com/yogasw/DockPanda/commit/8f901978a8763806be4c11eca186b3831bd7474d))
- feat(api): in-process bridge commands with per-origin permissions ([3b0b09f](https://github.com/yogasw/DockPanda/commit/3b0b09fe293b63c638a7a2fcb816ce8ea157ea99))
- feat(core): per-origin permission store for in-app pages ([c2d6230](https://github.com/yogasw/DockPanda/commit/c2d62300a218118fbfdff8d59e6bb257b245829d))

[Compare changes](https://github.com/yogasw/DockPanda/compare/v0.4.5...v0.5.0)

### Opening DockPanda on macOS

The app is signed ad hoc and not notarized, so macOS may say it is damaged or from an unidentified developer. After moving it to Applications, run once:

```sh
xattr -d com.apple.quarantine /Applications/DockPanda.app
```

See the [install guide](https://yogasw.github.io/DockPanda/guide/install#macos-says-the-app-is-damaged).


## v0.4.5 (2026-12-05)

- chore: bump version to 0.4.5 ([f137995](https://github.com/yogasw/DockPanda/commit/f1379951bb62a6e691dae6d1077de40cbcba6657))
- style(core): collapse a nested condition flagged by clippy ([ca13369](https://github.com/yogasw/DockPanda/commit/ca13369d1d6a11df0d2554b6586118b5e3142187))
- feat(shell): per-app profiles; the header profile is the main window's only ([2f3ab35](https://github.com/yogasw/DockPanda/commit/2f3ab35d1bc329aa121cfd10b67a4742abbce84d))
- docs: per-app profiles in the guide, API and SDK reference ([b26d83a](https://github.com/yogasw/DockPanda/commit/b26d83a9b340e46fd6e31ef87d115a359e84e34d))
- feat(host): open an app in a chosen profile; one live window per app and profile ([e943f2d](https://github.com/yogasw/DockPanda/commit/e943f2d536a4420b6a645b237cfb543229ccb8d6))
- feat(sdk): per-app profile calls and a contract fixture ([1c04e17](https://github.com/yogasw/DockPanda/commit/1c04e174e7c8fa1341084ed32cb1de81c79b0929))
- feat(api): per-app profiles: add, remove and open with a chosen one ([c3efce3](https://github.com/yogasw/DockPanda/commit/c3efce3157d7288bbc6888f0f0cdde9c9297839a))
- feat(core): per-app profile lists with migration on read ([d852a85](https://github.com/yogasw/DockPanda/commit/d852a85e31cd3e7db0b3a5d8154a120cef75feba))
- docs: installed apps API, scopes and a launch guide ([d6a24af](https://github.com/yogasw/DockPanda/commit/d6a24af15f5f0074b96cd9920d138be77a3eb176))
- feat(shell): show requested scopes on the connect card; hold bridge pages to grant scopes ([b248734](https://github.com/yogasw/DockPanda/commit/b248734f096d9de327b986a927bfe98cbe84ca2c))
- feat(sdk): installedApps client, connect scopes and a contract fixture ([9de2df7](https://github.com/yogasw/DockPanda/commit/9de2df73c8a19110f3631e112a54e5c55aa93d13))
- feat(api): list and launch installed apps behind an apps.launch scope ([6d817e3](https://github.com/yogasw/DockPanda/commit/6d817e32804d0be3ab8cba85e502aa4d3d4ca60f))
- feat(core): installed app catalog and permission scopes for grants ([dcfa7d8](https://github.com/yogasw/DockPanda/commit/dcfa7d83d3e5e162b66bb813d3876bbb5134bab4))
- Release notes now include a macOS section explaining that the app is ad-hoc signed and unnotarized, along with a terminal command and link to bypass Gatekeeper. ([#97](https://github.com/yogasw/DockPanda/pull/97))

[Compare changes](https://github.com/yogasw/DockPanda/compare/v0.4.4...v0.4.5)

### Opening DockPanda on macOS

The app is signed ad hoc and not notarized, so macOS may say it is damaged or from an unidentified developer. After moving it to Applications, run once:

```sh
xattr -d com.apple.quarantine /Applications/DockPanda.app
```

See the [install guide](https://yogasw.github.io/DockPanda/guide/install#macos-says-the-app-is-damaged).


## v0.4.4 (2026-12-05)

- This change bumps the version to 0 ([#93](https://github.com/yogasw/DockPanda/pull/93))
- The macOS app bundle ([#92](https://github.com/yogasw/DockPanda/pull/92))

[Compare changes](https://github.com/yogasw/DockPanda/compare/v0.4.3...v0.4.4)

### Opening DockPanda on macOS

The app is signed ad hoc and not notarized, so macOS may say it is damaged or from an unidentified developer. After moving it to Applications, run once:

```sh
xattr -d com.apple.quarantine /Applications/DockPanda.app
```

See the [install guide](https://yogasw.github.io/DockPanda/guide/install#macos-says-the-app-is-damaged).

## v0.4.3 (2026-12-05)

- The software version was updated to 0.4.3 to include a custom title bar, edge reveal, a default pinch zoom, menu inset, and manifest editor autosave. ([#86](https://github.com/yogasw/DockPanda/pull/86))
- The shell's manifest edit dialog now features autosave functionality and an improved JSON editor with better formatting, auto-completion, and keyboard navigation. ([#85](https://github.com/yogasw/DockPanda/pull/85))
- Windows now features a custom title bar and new settings to hide window controls and panel icons, with F11 acting as an escape hatch to restore all hidden interface elements. ([#83](https://github.com/yogasw/DockPanda/pull/83))
- feat(shell): correct panel offset and edge reveal for auto-hidden bars ([#81](https://github.com/yogasw/DockPanda/pull/81))
- Page pinch zoom and several display settings now default to enabled, and a reset zoom menu option has been added. ([#79](https://github.com/yogasw/DockPanda/pull/79))
- Opening the menu now shrinks the active app page instead of hiding it, and the settings menu has been reorganized into a cleaner layout. ([#77](https://github.com/yogasw/DockPanda/pull/77))

[Compare changes](https://github.com/yogasw/DockPanda/compare/v0.4.2...v0.4.3)

### Opening DockPanda on macOS

The app is signed ad hoc and not notarized, so macOS may say it is damaged or from an unidentified developer. After moving it to Applications, run once:

```sh
xattr -d com.apple.quarantine /Applications/DockPanda.app
```

See the [install guide](https://yogasw.github.io/DockPanda/guide/install#macos-says-the-app-is-damaged).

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

