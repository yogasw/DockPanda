# Permissions for pages inside DockPanda

Pages opened inside DockPanda can use the [SDK](../reference/sdk): open pages, manage panels and shortcuts, read and set the theme. There is nothing to pair and no token to copy. DockPanda knows a page by its origin, and the **first use shows one Allow / Don't allow card**.

## The one card

The first time a page from an origin uses the SDK, DockPanda shows a card with **Allow** and **Don't allow** and remembers your answer for that origin. Allow means every SDK function works for the site (open pages, manage panels and shortcuts, start installed apps). Don't allow means every call rejects with `permission_denied`. Nothing works until you answer; if nobody answers in three minutes the call rejects with `permission_timeout` and nothing is remembered.

## Changing your mind

Open the **⋯** menu while the page is open and use **This site: Allowed / Blocked**. Reload the page to apply it.

## Outside DockPanda

A page in an ordinary browser cannot call the SDK (`DockPanda.available` is `false`). The only link from outside is one-way: `dockpanda://open?url=...&profile=...` opens a page in a profile.
