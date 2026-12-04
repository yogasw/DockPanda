# Use with AI agents

DockPanda ships a ready-made **agent skill** so coding agents (Claude Code, Codex and others) know the API and SDK without reading the whole site.

- **Skill file:** [`skills/dockpanda/SKILL.md`](https://github.com/yogasw/DockPanda/blob/main/skills/dockpanda/SKILL.md). Copy the `skills/dockpanda` folder into your project's skills folder (for Claude Code: `.claude/skills/dockpanda/`).
- **llms.txt:** the same content at [`/llms.txt`](/llms.txt) for tools that read it from a URL.
- **OpenAPI:** [`contracts/openapi.yaml`](https://github.com/yogasw/DockPanda/blob/main/contracts/openapi.yaml) for client generators.

## Install the SDK without an npm account

Every release attaches the packed SDK, so no registry or token is involved:

```sh
npm install https://github.com/yogasw/DockPanda/releases/download/v0.3.0/dockpanda-sdk-0.3.0.tgz
# or with bun
bun add https://github.com/yogasw/DockPanda/releases/download/v0.3.0/dockpanda-sdk-0.3.0.tgz
```

Check it against `SHA256SUMS-sdk` from the same release. Publishing to the public npm registry is optional and only needs an `NPM_TOKEN` secret if you want `npm install @dockpanda/sdk` to work.
