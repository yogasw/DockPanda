# DockPanda repository guide

- `crates/dockpanda-core` owns URL validation, profile state and persistence. Keep the core independent of GUI and HTTP frameworks.
- `crates/dockpanda-api` adapts the loopback protocol to the core. The desktop host supplies native operations.
- `crates/dockpanda-host` owns the webviews and OS integration. Keep third-party integration behavior out of the core.
- `shells/` contains launcher UI. `contracts/` defines versioned wire schemas, and `sdk/` exposes the TypeScript-facing client.
- Use a feature branch and open a PR into develop. Run core/API tests, SDK tests, formatting, and the platform checks relevant to the change. Report what was verified on real platform runners.
- Stable dependency and toolchain versions must be pinned and tested. Commit lockfiles with dependency changes.
- Only a release batch promotes changes to master. Preserve the Develop-Head trailer and squash the batch into one commit.
- English only, everywhere in this repository: code, comments, UI text, docs, CHANGELOG, release notes, commit messages, PR titles and bodies, and planning documents. Do not write Indonesian (or any other language) here, even when the request was written in another language.
- New shell UI must use CSS variables, never literal colors, radii, spacing, shadows or fonts. Give each new surface its own tokens (defaulting to the palette) in `shells/default/style.css`, list them in `docs/reference/theme.md`, and give its container a stable `data-part`. The token names are a public contract: do not rename or remove one.
- New per-app settings go in the manifest schema (`contracts/manifest.schema.json`), not in hand-built UI. Give the field a `title`, `description`, `default` (toggles), `enum` where it has choices, an `x-group` and an `x-widget` hint: the shell's Add server and Edit manifest forms, the editor's autocomplete, the docs and `GET /v1/manifest/schema` are all generated from that file, so a field needs no shell code. Update the parser in `crates/dockpanda-core/src/manifest.rs`, `docs/reference/manifest.md`, the SDK types and a contract fixture together. Behaviour for a field (what the shell does with it) is wired in the behaviour registry in `shells/default/main.js`, keyed by field path; a field with no entry is only stored and exposed through the SDK. The classic shortcut fields only mirror the manifest.
