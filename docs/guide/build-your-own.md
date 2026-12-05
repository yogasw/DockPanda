# Build your own launcher

DockPanda is a toolkit as well as an app. You can replace the built-in shell, rename the product, and compile a launcher with your own identity. Both the official app and your build use the same core, API and SDK.

## Prerequisites

- Rust, via rustup. The compiler version is pinned in `rust-toolchain.toml`.
- The [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for your OS (WebView2 on Windows, WebKitGTK and a few `-dev` packages on Linux).
- `cargo install tauri-cli --locked` (used by `cargo xtask dev` and `build`).
- Node.js, for the SDK and examples.

Run the checker:

```sh
cargo xtask doctor
```

## launcher.toml

The launcher is described by one file. The default is at the repository root:

```toml
[app]
id = "com.dockpanda.desktop"
name = "DockPanda"

[shell]
assets_dir = "shells/default"
start_url = ""
```

Create your own by copying `examples/custom-shell/launcher.toml`, then change the app identity and point `assets_dir` at a folder containing an `index.html`. See the [launcher.toml reference](../reference/launcher-toml) for every key and validation rule.

## A custom shell

A shell is just web assets. `index.html` is loaded as the launcher UI and talks to the same operations as everyone else. Start from:

- `shells/default`: the built-in address bar shell.
- `examples/custom-shell`: a small dock with Add Server.
- `examples/add-server-dashboard`: a dashboard served from a local proxy that uses `@dockpanda/sdk` and never exposes the token to the page.

Set `start_url` to open a hosted dashboard or your own server instead of the local assets (must be `http://` or `https://`).

## xtask commands

```sh
cargo xtask doctor                                   # check the toolchain
cargo xtask dev   --config launcher.toml             # run in development
cargo xtask build --config examples/custom-shell/launcher.toml --release
```

`dev` and `build` validate the configuration, write a generated Tauri configuration, and call `cargo tauri dev|build` in `crates/dockpanda-host`. Pass `--release` to `build` for an optimized bundle. `build` runs on the host OS only; you cannot cross-compile installers.

## Run the tests

```sh
cargo test --locked -p dockpanda-core -p dockpanda-api
npm --prefix sdk test
```

## Project layout

| Path | Role |
|---|---|
| `crates/dockpanda-core` | URL validation, profile state, persistence. No GUI or HTTP dependencies. |
| `crates/dockpanda-api` | The in-process command layer behind `window.dockpanda`. |
| `crates/dockpanda-host` | Webviews and OS integration. |
| `shells/` | Launcher UI. |
| `contracts/` | Versioned wire schemas (OpenAPI). |
| `sdk/` | TypeScript-facing client. |
| `examples/` | Custom shell, dashboard, MV3 witness, recipe fixture. |
| `xtask/` | The `cargo xtask` developer CLI. |

Read [Architecture](../architecture) for how a command travels from the SDK to the webview.
