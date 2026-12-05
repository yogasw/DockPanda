# DockPanda SDK

This ESM package provides a typed client for the local DockPanda API. It requires a Node.js runtime with Fetch and Web Streams, or an equivalent environment that can reach the loopback endpoint. Keep the bearer token in a trusted local process. Get the token and endpoint from DockPanda's Local API settings. Rotate the token there to revoke access.

```sh
npm install ./dockpanda-sdk-0.1.0.tgz
```

```js
import { DockPandaClient } from "@dockpanda/sdk";

const client = new DockPandaClient({ token: process.env.DOCKPANDA_TOKEN });
const { features } = await client.capabilities.get();
const { windowId } = await client.open({ url: "https://example.com", profile: "default" });
console.log(windowId);

if (features.events?.available) {
  const controller = new AbortController();
  process.once("SIGINT", () => controller.abort());
  for await (const event of client.events.subscribe({ signal: controller.signal })) {
    console.log(event.type, event.panelId);
  }
}
```

Check capabilities before calling backend-dependent operations. Native targets, overlapping layout, notifications and audio may return `unsupported_capability`. Errors expose the API code and HTTP status. For reconnects, obtain a fresh panel list and pass the last processed event ID when subscribing again. Recent replay is bounded and event timestamps use Unix milliseconds.

Install a site as an app: `client.apps.inspect(url)` reads the site's manifest, title and icon, and `client.shortcuts.create({ name, url, icon, themeColor, standalone: true, isolated: true })` saves it with its own profile. `showAddressBar: true` shows the address bar for that app in the built-in shell (off by default).
