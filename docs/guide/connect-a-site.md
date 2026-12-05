# Site permissions

Pages opened inside DockPanda can use the [SDK](../reference/sdk): open pages, manage panels and shortcuts, read and set the theme. There is nothing to pair and no token to copy. DockPanda knows a page by its origin, and **every site is allowed by default**.

## What you control

Open **Site permissions** in the shell menu. Each site that used the SDK is listed with when it last did.

- **Allowed / Blocked** switch: a blocked site's SDK calls are all refused with `origin_blocked`.
- **Reset** forgets the site: it is allowed again and will be asked again for sensitive permissions.

## The one-time card

A few capabilities are sensitive. Starting the apps installed on this computer (`apps.launch`) is one: the first time a site uses it, DockPanda shows a card with **Allow** and **Deny**. Your answer is remembered per site and shown in the list. A Deny makes that call reject with `permission_denied`; plain calls from the same site keep working. If nobody answers in three minutes the call rejects with `permission_timeout` and nothing is remembered.

## Outside DockPanda

A page in an ordinary browser cannot call the SDK (`DockPanda.available` is `false`). The only link from outside is one-way: `dockpanda://open?url=...&profile=...` opens a page in a profile.
