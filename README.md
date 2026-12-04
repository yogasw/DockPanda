# DockPanda

DockPanda is a desktop browser launcher with local profiles and a loopback API for opening web pages. The built-in shell opens directly to the address bar.

**Documentation:** <https://yogasw.github.io/DockPanda/> (source in [docs](docs)).

## Try a Windows candidate

Open the build workflow for the PR you want to test and download the Windows artifact. Extract it, verify the installer against SHA256SUMS, and run the installer. Use the version and commit shown on the workflow run when reporting results.

## Develop locally

Install Rust using rustup and the Tauri development prerequisites for your platform. The repository pins the Rust compiler in rust-toolchain.toml and locks dependencies in Cargo.lock.

```sh
cargo xtask doctor
cargo xtask dev --config launcher.toml
cargo test --locked -p dockpanda-core -p dockpanda-api
npm --prefix sdk test
```

Use `cargo xtask build --config examples/custom-shell/launcher.toml --release` to build the custom shell on the host OS. See [architecture](docs/architecture.md) and [contributing](CONTRIBUTING.md).
