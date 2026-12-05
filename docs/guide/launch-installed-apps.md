# Launch installed apps <Badge type="tip" text="new" />

A connected app can show the programs installed on this computer and start one, the way a Start menu or a launcher does. A "Native app" picker in a dashboard is built on two calls.

## Permission

Installed-apps calls are plain SDK functions, gated by the same per-origin decision as every other call: once the user has allowed the site on the Allow / Don't allow card, they work. A blocked site gets `permission_denied`.

```js
import { DockPanda } from "@dockpanda/sdk";

const dockpanda = await DockPanda.connect();
```

## List and launch

```js
const { features } = await dockpanda.capabilities.get();
if (features.installedApps?.available) {
  const { apps } = await dockpanda.installedApps.list();
  // [{ id: "app_9f2c41d07a3b5e68", name: "Notepad++", kind: "start-menu" }, …]
  await dockpanda.installedApps.launch(apps[0].id);
}
```

- `id` is stable for one program, so you can save it and launch it later. Launching an id that is no longer installed answers `404 app_not_found`: list again.
- `icon` is optional (a small PNG `data:` URL). Show a letter tile when it is missing.
- `launch` resolves when the process has started, not when its window is on screen.

## Where the list comes from

| System | Sources |
|---|---|
| Windows | Start Menu shortcuts (all users and the current user) and programs registered under App Paths |
| macOS | `.app` bundles in `/Applications`, `/System/Applications` and `~/Applications` |
| Linux | `.desktop` files in the usual `applications` folders, including Flatpak and Snap exports |

The scan is cached for about a minute. Uninstallers and readmes are left out, and a program listed twice appears once.

## Why it is safe to expose

- A launch carries **only an id**. DockPanda looks the id up in its own scanned list and starts that entry; a path, a command or a made-up id is refused (`400 invalid_app_id` or `404 app_not_found`).
- Programs are started directly, never through a shell, and no arguments from the request are ever passed.
- Both calls need the site to be allowed; a blocked site gets `permission_denied`.

See the [bridge reference](../reference/api) for every error and the [SDK reference](../reference/sdk) for the methods. To put a launched program's window inside the launcher, see [Panels](./panels).
