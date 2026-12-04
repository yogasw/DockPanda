# Use with AI agents

DockPanda ships a ready-made **agent skill** so coding agents (Claude Code, Codex and others) know the API and SDK without reading the whole site.

- **Skill file:** [`skills/dockpanda/SKILL.md`](https://github.com/yogasw/DockPanda/blob/main/skills/dockpanda/SKILL.md). Copy the `skills/dockpanda` folder into your project's skills folder (for Claude Code: `.claude/skills/dockpanda/`).
- **llms.txt:** the same content at [`/llms.txt`](/llms.txt) for tools that read it from a URL.
- **OpenAPI:** [`contracts/openapi.yaml`](https://github.com/yogasw/DockPanda/blob/main/contracts/openapi.yaml) for client generators.

## How an agent connects

An agent that writes code against DockPanda never needs a token pasted into its prompt. The code asks, and **you** click Allow:

```js
import { DockPanda } from "@dockpanda/sdk";

const dockpanda = await DockPanda.connect({ name: "Release assistant" });
await dockpanda.panels.open({ url: "https://example.com" });
```

DockPanda shows a card with the app name and what it may do (open pages, manage panels and shortcuts); the call returns after Allow. If you click Deny it rejects with `code: "denied"` and the agent should stop and tell you, not retry: a denial lasts 24 hours. `busy` means another app has a card open, and `unavailable` means DockPanda is not running. See [Connect a site or app](./connect-a-site) and [`DockPanda.connect()`](../reference/sdk#dockpanda-connect-options).

An agent running as a script has no `localStorage`; give `connect()` a `storage` object (for example one backed by a file in the project) to keep its key between runs. Tell the agent to treat that file like a password and never print it.

For a page with no build step, import the single-file SDK from a CDN, pinned to a release tag:

```js
import { DockPanda } from "https://cdn.jsdelivr.net/gh/yogasw/DockPanda@v0.3.0/sdk/src/index.js";
```

## Install the SDK without an npm account

Every release attaches the packed SDK, so no registry or token is involved:

```sh
npm install https://github.com/yogasw/DockPanda/releases/download/v0.3.0/dockpanda-sdk-0.3.0.tgz
# or with bun
bun add https://github.com/yogasw/DockPanda/releases/download/v0.3.0/dockpanda-sdk-0.3.0.tgz
```

Check it against `SHA256SUMS-sdk` from the same release. Publishing to the public npm registry is optional and only needs an `NPM_TOKEN` secret if you want `npm install @dockpanda/sdk` to work.
