# CI scope

A pull request only runs the checks its changed files can affect. The `changes` job in `pr-check` runs `scripts/ci-scope.py` on the list of changed files and turns it into the jobs that are needed. Release and candidate builds always run everything; so does a repository variable `DOCKPANDA_CI_SCOPE=full`.

Each changed file adds the jobs of the first rule it matches. A file that matches no rule adds nothing; only the build inputs in the last row (Rust sources and Cargo/toolchain files) add everything.

| Changed path | Rust tests, fmt, clippy | SDK tests | Shell UX tests | Windows | Linux | macOS | Android + emulator | iOS |
|---|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|
| `docs/**`, any `*.md`, `LICENSE`, `.gitignore`, `VERSION`, and any other file no rule names | | | | | | | | |
| `.github/workflows/*.yml` (YAML is parsed) | | | | | | | | |
| `.github/build-targets`, `skills/**`, `scripts/release-*` | | | | | | | | |
| `shells/**`, `tests/**` | | | ✔ | | | | | |
| `sdk/**`, `examples/**` | | ✔ | | | | | | |
| `contracts/**` | ✔ | ✔ | | | | | | |
| `crates/dockpanda-native/**` | | | | ✔ | ✔ | | | |
| `crates/dockpanda-host/src/desktop.rs`, `window_control.rs`, `native_panels.rs`, `extensions.rs`, `updater.rs`, `scripts/measure-startup.py`, `scripts/profile-smoke-fixture.py` | | | | ✔ | ✔ | ✔ | | |
| `crates/dockpanda-host/src/mobile.rs` | | | | | | | ✔ | ✔ |
| `crates/dockpanda-host/gen/**`, `scripts/build-android-apk.sh`, `scripts/android-emulator-smoke.sh`, `.github/gradle/**` | | | | | | | ✔ | |
| `scripts/windows-installer-smoke.ps1` | | | | ✔ | | | | |
| Build inputs: `crates/dockpanda-core/**`, `crates/dockpanda-api/**`, `xtask/**`, `Cargo.*`, `rust-toolchain.toml`, `.cargo/**`, `crates/dockpanda-host` config and other sources, `scripts/stage-version.py` | ✔ | ✔ | ✔ | ✔ | ✔ | ✔ | ✔ | ✔ |

A pull request needs the union of its files. A platform also runs only if it is enabled in the repository variables or `.github/build-targets`, and the Android jobs only for pull requests into `develop`. The log of the `changes` job prints `Needs: ...`.

## Settings

What a build includes is set with repository variables; see [Choose what CI builds](./contributing#choose-what-ci-builds). `DOCKPANDA_CI_SCOPE=full` makes every pull request run the full set.
