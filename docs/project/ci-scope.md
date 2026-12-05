# CI scope

A pull request only runs the checks its changes can affect. The `changes` job in `pr-check` looks at the changed files and picks one scope. Release and candidate builds always run everything.

| Scope | Changed files (all of them must match) | What runs |
|---|---|---|
| `docs` | `docs/**`, `README.md`, `CONTRIBUTING.md`, `AGENTS.md`, `CHANGELOG.md` | Nothing |
| `ci` | the above plus `.github/workflows/*.yml` | Workflow YAML is parsed; nothing builds |
| `light` | the above plus `shells/**`, `sdk/**`, `tests/**`, `examples/**`, `skills/**`, `contracts/**`, `.gitignore`, `LICENSE` | `verify` only: Rust unit tests, clippy, SDK tests, shell UX tests |
| `full` | anything else: `crates/**`, `xtask/**`, `Cargo.*`, `VERSION`, `scripts/**`, `.github/build-targets`, `.github/gradle/**`, config files | `verify` and every platform build listed in `.github/build-targets` |

One file outside a scope's list moves the whole pull request to the next wider scope. The log of the `changes` job prints the chosen scope (`Scope: light`).

Android jobs also run only for pull requests into `develop`, and a platform runs only if it is listed in `.github/build-targets`.

## Settings

What a build includes, and whether scoping applies at all, is set with repository variables; see [Choose what CI builds](./contributing#choose-what-ci-builds). `DOCKPANDA_CI_SCOPE=full` makes every pull request run the full set.
