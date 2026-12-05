# App manifest example

Creates a kiosk-style app from a template, reads its manifest, patches one display option, and validates a hand-written manifest without saving it. It uses `@dockpanda/sdk` against a running DockPanda.

```sh
DOCKPANDA_TOKEN=<token from Settings → Local API> node examples/app-manifest/manifest.mjs
```

See [App manifest](../../docs/reference/manifest.md) for every field.
