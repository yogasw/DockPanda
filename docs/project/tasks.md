# Tasks & roadmap

A snapshot of where DockPanda stands, derived from the implementation plan. Status is one of **Done**, **In progress**, **Open** or **Blocked**. Milestones follow the plan: M0 engine risk, M1 core and build, M2 contract and SDK, M3 shell and customization, M4 extra capabilities, M5 packaging and acceptance.

Last reviewed: 5 December 2026.

<div class="task-legend">
<span class="st st-done">Done</span>
<span class="st st-progress">In progress</span>
<span class="st st-open">Open</span>
<span class="st st-blocked">Blocked</span>
</div>

## M0: Engine risk

| Task | Status | Milestone | Evidence |
|---|---|---|---|
| Windows prototype: two persistent profiles, layout, fullscreen, restart | <span class="st st-done">Done</span> | M0 | [Windows CI job](https://github.com/yogasw/DockPanda/actions/runs/47363459116/job/145146863655) |
| Windows MV3 extension from a local folder, per-profile content script | <span class="st st-done">Done</span> | M0 | [Windows CI job](https://github.com/yogasw/DockPanda/actions/runs/47363459116/job/145146863655) |
| Chromium-based engine comparison for macOS and Linux extensions | <span class="st st-open">Open</span> | M0 | Needed only if one extension package must work on all three OSes |
| Real-extension check (password manager): unlock, autofill, restart, two profiles | <span class="st st-open">Open</span> | M0 | Test plan in the implementation plan |
| One native app panel prototype | <span class="st st-open">Open</span> | M0 | Backend reports the capability as unavailable |

## M1: Core and build

| Task | Status | Milestone | Evidence |
|---|---|---|---|
| Bootstrap repository and `develop`, `master`, `release` branches | <span class="st st-done">Done</span> | M1 | 4 Dec 2026 |
| Initial implementation pushed, draft PR to `develop` | <span class="st st-done">Done</span> | M1 | [PR #1](https://github.com/yogasw/DockPanda/pull/1) |
| Pin Rust toolchain; core, API and SDK checks in CI | <span class="st st-done">Done</span> | M1 | [CI run](https://github.com/yogasw/DockPanda/actions/runs/47363459116): 14 Rust, 3 SDK, 2 dashboard tests |
| Profile and shortcut persistence with stable IDs | <span class="st st-done">Done</span> | M1 | [CI run](https://github.com/yogasw/DockPanda/actions/runs/47363459116) |
| Docs-only PRs skip compilation | <span class="st st-done">Done</span> | M1 | `pr-check` workflow |
| Single `VERSION` source injected into all build outputs | <span class="st st-done">Done</span> | M1 | `scripts/stage-version.py`, CI `--version` checks |
| Cold vs warm Actions cache measurements | <span class="st st-progress">In progress</span> | M1 | [CI cache measurements](./ci-cache): manual `measure-cache` workflow added; no baseline recorded until it has run on GitHub |

## M2: Contract and SDK

| Task | Status | Milestone | Evidence |
|---|---|---|---|
| OpenAPI v1: windows, profiles, shortcuts, panels, layout, fullscreen, events | <span class="st st-done">Done</span> | M2 | [`contracts/openapi.yaml`](https://github.com/yogasw/DockPanda/blob/develop/contracts/openapi.yaml) |
| Typed ESM SDK installable from a packed tarball | <span class="st st-done">Done</span> | M2 | [CI run](https://github.com/yogasw/DockPanda/actions/runs/47364726108) |
| Panel layout with revisions and overlap rejection | <span class="st st-done">Done</span> | M2 | Windows CI, two-panel layout |
| SSE event stream with replay | <span class="st st-done">Done</span> | M2 | [Events](../reference/events) |
| Permission for pages: one Allow / Don't allow card per origin, "This site" toggle in the menu (replaced the loopback CORS allowlist and pairing) | <span class="st st-done">Done</span> | M2 | API tests for the per-origin decision and the card; shell UX tests for the card and the toggle |
| Connect a site or app: Allow / Deny, per-origin grants, CORS and Private Network Access | <span class="st st-done">Done</span> | M2 | [Connect a site or app](../guide/connect-a-site) |
| Cross-client fixture tests (same fixtures through SDK and HTTP) | <span class="st st-done">Done</span> | M2 | `contracts/fixtures` replayed by the API and the SDK in CI |
| Remaining events: fullscreen, badge, notification, capabilities changed | <span class="st st-open">Open</span> | M2 | Defined in the plan, not emitted yet |
| `dockpanda://open?url=` deep link, validated in core, no token needed | <span class="st st-done">Done</span> | M2 | Registered by the installers since [v0.1.1](https://github.com/yogasw/DockPanda/releases/tag/v0.1.1); core tests; `shortcut=` links in the app shell |

## M3: Shell and customization

| Task | Status | Milestone | Evidence |
|---|---|---|---|
| Built-in shell: address bar, navigation, profile picker | <span class="st st-done">Done</span> | M3 | [Windows CI job](https://github.com/yogasw/DockPanda/actions/runs/47363459116/job/145146863655) |
| Custom shell kit and `cargo xtask doctor/dev/build` | <span class="st st-done">Done</span> | M3 | [Build your own launcher](../guide/build-your-own) |
| Add Server dashboard example | <span class="st st-progress">In progress</span> | M3 | Rewritten for the in-app SDK; logic tests with a fake client pass; opening it inside the installed app is a manual check |
| UI/UX acceptance: keyboard, reduced motion, dense dock, failure state | <span class="st st-done">Done</span> | M3 | `tests/shell-ux.spec.mjs` runs in the verify job (desktop, small and mobile viewports, contrast, overflow) |

## M4: Extra capabilities

| Task | Status | Milestone | Evidence |
|---|---|---|---|
| OS notifications, per-panel audio, badges | <span class="st st-open">Open</span> | M4 | Offline fixture exists; real Slack and OS permission results missing |
| Recipes (site integration packages) | <span class="st st-open">Open</span> | M4 | Fixture in `examples/recipe-fixture` |
| Native application panels (Windows) | <span class="st st-progress">In progress</span> | M4 | API, SDK and host code built by the Windows job; embedding a real app window still needs a desktop session |
| Window controls, tray, close to tray, desktop shortcut via API and SDK | <span class="st st-progress">In progress</span> | M4 | API and SDK tests; host code compiles on all desktop targets; tray behavior needs a desktop session |
| Fullscreen, badge, notification and capability events | <span class="st st-done">Done</span> | M4 | [Events](../reference/events); fixtures replayed in CI |
| Slack Web in a panel with notifications | <span class="st st-blocked">Blocked</span> | M4 | Needs test accounts and a desktop session |
| Extensions on macOS and Linux | <span class="st st-blocked">Blocked</span> | M4 | Waiting on the engine decision in M0 |

## M5: Packaging and acceptance

| Task | Status | Milestone | Evidence |
|---|---|---|---|
| Windows 0.1.0 x64 installers (MSI, EXE), install/launch/uninstall smoke | <span class="st st-done">Done</span> | M5 | [Windows artifacts](https://github.com/yogasw/DockPanda/actions/runs/47363459116/artifacts/15854069364) |
| Android APK built in CI and attached to releases (single-page mode) | <span class="st st-done">Done</span> | M5 | `DockPanda_0.3.0_android-arm64.apk` in [v0.3.0](https://github.com/yogasw/DockPanda/releases/tag/v0.3.0); device test tracked below |
| Android APK install and launch on an emulator | <span class="st st-done">Done</span> | M5 | [Emulator job](https://github.com/yogasw/DockPanda/actions/runs/47446631068): MainActivity displayed in 2.9 s, the activity is displayed (the earlier health check went away with the local server) ([details](./ci-measurements#android-emulator)) |
| iOS library compiled for device and simulator | <span class="st st-progress">In progress</span> | M5 | Compile check only; no installable build |
| Per-profile cookie storage on mobile | <span class="st st-open">Open</span> | M5 | Mobile webviews share one store today |
| Linux DEB and AppImage, macOS DMG, startup smoke | <span class="st st-done">Done</span> | M5 | [CI run](https://github.com/yogasw/DockPanda/actions/runs/47363459116) |
| Batch release to `master`, generated changelog, GitHub Releases | <span class="st st-done">Done</span> | M5 | Bot-driven end to end for [v0.3.0](https://github.com/yogasw/DockPanda/releases/tag/v0.3.0): release PR, promote PR, candidate build, publish |
| Documentation site on GitHub Pages | <span class="st st-done">Done</span> | M5 | [yogasw.github.io/DockPanda](https://yogasw.github.io/DockPanda/), deployed from `main` |
| Gemini-written release notes | <span class="st st-done">Done</span> | M5 | [v0.3.0 notes](https://github.com/yogasw/DockPanda/releases/tag/v0.3.0); defaults to the latest Flash alias, English only |
| Startup time and memory measurements on a reference machine | <span class="st st-done">Done</span> | M5 | [CI run](https://github.com/yogasw/DockPanda/actions/runs/47446631068): warm start 24 ms (Windows), 51 ms (Linux), 362 ms (macOS); RAM in [CI measurements](./ci-measurements#latest-results) |

## How status is decided

A feature is marked **Done** only after it passed on the target platform. Fixture results are not counted as real-product results, and partial results show up in [Capabilities](../reference/capabilities). Contribute through the [contributing guide](./contributing).
