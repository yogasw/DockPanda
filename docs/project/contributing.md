# Contributing

## Workflow

1. Create a feature branch and open a PR into `develop`.
2. In the PR, describe the user-visible behavior, the commands you ran and their results. For desktop behavior, include the OS and the workflow artifact you used.
3. Keep local profile data and integration credentials out of commits.

Only a release batch promotes changes to `master`. When a batch is ready, a maintainer bumps `VERSION` on `develop`. The promotion workflow opens a single PR to `master`; squash it and preserve the `Develop-Head` trailer. A generated `master` → `release` PR then builds, verifies and publishes the packages and checksums.

## Repository map

| Path | Owns |
|---|---|
| `crates/dockpanda-core` | URL validation, profile state and persistence. Keep it independent of GUI and HTTP frameworks. |
| `crates/dockpanda-api` | Runs the in-process command layer (per-origin permissions, operations) on top of the core. The desktop host supplies native operations. |
| `crates/dockpanda-host` | Webviews and OS integration. Keep third-party integration behavior out of the core. |
| `shells/` | Launcher UI. |
| `contracts/` | Versioned wire schemas. |
| `sdk/` | TypeScript-facing client. |

## Checks to run

```sh
cargo fmt --all -- --check
cargo test --locked -p dockpanda-core -p dockpanda-api -p xtask
cargo clippy --locked -p dockpanda-core -p dockpanda-api -p xtask --all-targets -- -D warnings
npm --prefix sdk ci && npm --prefix sdk test
npm --prefix examples/add-server-dashboard test
```

Also run the platform checks relevant to your change and report what you verified on real platform runners. Changes confined to `docs/` skip the Rust and installer jobs.

## Code standards

- Document public Rust APIs with Rustdoc and SDK behavior with TSDoc. Explain invariants and failure behavior in comments.
- Update the versioned contract and examples in the same PR when wire behavior changes.
- Adapters belong outside the core. Add their platform requirements and a deterministic test fixture where feasible. Core tests must run without a GUI or a live service.
- Pin stable dependency and toolchain versions, test them, and commit lockfiles with dependency changes.

## Working on these docs

```sh
cd docs
npm install --no-audit --no-fund
npx vitepress dev .
```

The site builds with VitePress and is deployed to GitHub Pages from `develop` by the `docs` workflow. Write in English, use neutral example domains such as `example.com`, and never paste real tokens.

## Release automation setup

Release automation uses a credential named `DOCKPANDA_RELEASE_TOKEN` with access to read Actions, push only the promotion branches and open PRs. Optional `GEMINI_API_KEY` and `DOCKPANDA_GEMINI_MODEL` enable language-model summaries. Commit and PR titles supply the default release notes.

Source: [`CONTRIBUTING.md`](https://github.com/yogasw/DockPanda/blob/develop/CONTRIBUTING.md) and [`AGENTS.md`](https://github.com/yogasw/DockPanda/blob/develop/AGENTS.md).

## Choose what CI builds

Set these in GitHub under **Settings → Secrets and variables → Actions → Variables**. No file edit and no commit is needed; the next run picks them up.

| Variable | Used for | Example |
|---|---|---|
| `DOCKPANDA_PR_TARGETS` | Platforms a pull request builds | `all !ios` |
| `DOCKPANDA_RELEASE_TARGETS` | Platforms release and candidate builds produce and publish | `windows linux macos android` |
| `DOCKPANDA_CI_SCOPE` | `full` turns the changed-files scoping off (see [CI scope](./ci-scope)); empty or `auto` keeps it | `full` |

Words are separated by spaces or commas: `windows`, `linux`, `macos`, `android`, `ios`, `emulator` (the Android emulator smoke test), `all`, and `!name` to remove one. A list of only `!name` words starts from everything. A variable that is empty falls back to `.github/build-targets` (one platform per line, `#` skips a line), and without that file everything is built. `emulator` follows `android` when the list comes from the file or the default, but must be listed itself (or come from `all`) in a variable. The SDK always ships. Release targets must stay the same between the release pull request build and the merge that publishes it.

## Secrets are optional

The repository builds, tests and publishes releases with the default GitHub token. Nothing has to be configured.

| Optional setting | What it adds | Without it |
|---|---|---|
| `DOCKPANDA_RELEASE_TOKEN` secret (contents + pull requests + administration) | The bot opens the `release: vX` PR to master and the master → release PR, updates the changelog PR, and turns GitHub Pages on | The workflows end with a notice; open those two PRs by hand (`scripts/release-batch.sh` builds the promotion branch) |
| GitHub Pages set to *GitHub Actions* | The docs site is published | The docs are built and checked, not deployed |
| `GEMINI_API_KEY` secret | One-sentence summaries in release notes, using `gemini-flash-latest` (falls back to `gemini-flash-lite-latest`) | Release notes use the PR titles |
| `DOCKPANDA_GEMINI_MODEL` variable | Pins another model, e.g. `gemini-3.8-flash`; the latest aliases stay as fallback | The latest Flash alias is used |
| Android release keystore | A release-signed APK | The APK is debug-signed (installable, shows as a test build) |
