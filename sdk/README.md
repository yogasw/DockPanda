# DockPanda SDK

This ESM package is the typed client for pages that run inside DockPanda. There is no endpoint and no token: DockPanda injects `window.dockpanda` and the SDK calls it. Outside DockPanda `DockPanda.available` is `false`.

```sh
npm install ./dockpanda-sdk-0.1.0.tgz
```

```js
import { DockPanda } from "@dockpanda/sdk";

if (DockPanda.available) {
  const dockpanda = await DockPanda.connect();
  await dockpanda.open({ url: "https://example.com", profile: "default" });
}
```
