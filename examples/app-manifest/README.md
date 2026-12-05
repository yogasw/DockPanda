# App manifest example

`manifest.mjs` is a browser module: it creates a kiosk-style app from a template, reads its manifest, patches one display option, and validates a hand-written manifest without saving it. It uses `@dockpanda/sdk`, so it must run in a page that DockPanda opened (allow the site once when the card appears), for example by importing it from a page you serve and open inside DockPanda.

See [App manifest](../../docs/reference/manifest.md) for every field.
