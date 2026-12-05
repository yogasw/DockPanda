# Introduction

DockPanda is a desktop browser launcher. You type a URL, press Enter, and the page opens in a local **profile** with its own cookies and logins. Around that core it adds a dock of saved **shortcuts**, embedded web **panels** inside one workspace window, and an **in-app SDK** so the pages you open can open pages and manage panels for you.

It is built with Rust and Tauri, runs on Windows, macOS and Linux (with a single-page mode for [Android and iOS](./mobile)), and needs no account or cloud service. Links like `dockpanda://open?url=…` open pages from anywhere ([Deep links](./deep-links)).

## What you get

| Piece | What it does |
|---|---|
| [Profiles](./profiles) | Separate cookies, storage and logins per profile. Open the same site twice with two accounts. |
| [Shortcuts & dock](./shortcuts) | Save a server or app once, then open it again after a restart. Optionally start it fullscreen. |
| [Panels & layout](./panels) | Web pages live as panels in one window. Move, resize, hide and maximize them. |
| [Bridge operations](../reference/api) | What a page inside DockPanda can call through `window.dockpanda`. No server, no token. |
| [SDK](../reference/sdk) | A typed JavaScript client for those operations. |
| [Extensions](./extensions) | Load a Manifest V3 extension from a local folder (Windows today). |

## Built for wick

DockPanda is the desktop launcher for **wick**, a self-hosted AI agent workspace. Add your wick server as a shortcut, open it fullscreen in its own profile, and let wick open chats and links as DockPanda panels through the SDK. See [Use with wick](./wick).

## How it fits together

```text
 page in DockPanda ──window.dockpanda──▶ desktop host ──▶ command layer ──▶ core (profiles, shortcuts)
                                              │
                                              └──▶ webviews
```

The adapter authenticates each request, resolves the profile through the core, and asks the desktop host to create the webview on its UI thread. The full path is described in [Architecture](../architecture).

## Status

DockPanda is young. Windows is the most tested platform; Linux and macOS packages are built and smoke-tested in CI. Track what is done and what is open on the [Tasks & roadmap](../project/tasks) page, and check [Capabilities](../reference/capabilities) at runtime for what the current backend supports.

## Next steps

- [Install DockPanda](./install)
- [Open your first page](./quick-start)
- [Call DockPanda from a page](../reference/sdk)
