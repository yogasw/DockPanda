# launcher.toml

`launcher.toml` describes one launcher build: its identity and its shell. It is read by `cargo xtask dev` and `cargo xtask build`.

```toml
[app]
id = "com.example.browser"
name = "Example Browser"
icon = "assets/icon.png"      # optional

[shell]
assets_dir = "shells/default"  # must contain index.html
start_url = ""                 # optional, http(s) only

[update]
repo = "owner/name"            # optional, GitHub repository the in-app updater reads
```

## `[app]`

| Key | Required | Rule |
|---|---|---|
| `id` | yes | Reverse-domain identifier with at least two dot-separated parts, such as `com.example.browser`. Only letters, digits, `.` and `-`. |
| `name` | yes | Product name. Must not be empty. |
| `icon` | no | Path to the app icon. |

## `[shell]`

| Key | Required | Rule |
|---|---|---|
| `assets_dir` | yes | Folder containing `index.html`. Relative paths resolve from the repository root where you run `xtask`. |
| `start_url` | no | If set and not empty, must start with `http://` or `https://`. When present the launcher starts there instead of the local shell page. |

## `[update]`

| Key | Required | Rule |
|---|---|---|
| `repo` | no | `owner/name` of the GitHub repository whose releases the in-app updater checks. Defaults to DockPanda's own. See [Updates](../guide/updates#point-a-fork-at-your-own-releases). |

## Validation

`cargo xtask dev|build --config <file>` fails with a clear message when:

- `app.id` is not a reverse-domain identifier,
- `app.name` is empty,
- `shell.assets_dir` does not contain `index.html`,
- `shell.start_url` is not HTTP or HTTPS,
- `update.repo` is not `owner/name`.

## Examples

| File | Shows |
|---|---|
| `launcher.toml` | The default built-in shell. |
| `examples/custom-shell/launcher.toml` | A small dock with Add Server. |
| `examples/add-server-dashboard/launcher.toml` | A dashboard served by a small static server via `start_url`. |

See [Build your own launcher](../guide/build-your-own).
