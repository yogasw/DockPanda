# Deep links <Badge type="tip" text="new" />

A `dockpanda://` link lets any web page or app hand a URL to DockPanda **without the API token**. The OS starts DockPanda (or focuses it if it is already running), and DockPanda validates the link before it opens a panel.

```text
dockpanda://open?url=https%3A%2F%2Fexample.com%2Fchat&profile=work
```

| Part | Rule |
|---|---|
| Action | Only `open` is supported. Any other action is rejected. |
| `url` | **Required** unless `shortcut` is given. Absolute `http://` or `https://` URL, percent-encoded. |
| `profile` | Optional profile display name. When it is left out the `default` profile is used. |
| `shortcut` | The id of a saved [shortcut](./shortcuts). Opens or focuses that app in its own profile and ignores `url` and `profile`. Desktop shortcuts use this form: `dockpanda://open?shortcut=<uuid>`. An id that is not a UUID is refused. |

The forms `dockpanda:open?…` and `dockpanda:///open?…` are accepted too, because operating systems differ in how they pass custom-scheme links.

## Use it from a page

```html
<a href="dockpanda://open?url=https%3A%2F%2Fexample.com">Open in DockPanda</a>
```

```js
const link = `dockpanda://open?url=${encodeURIComponent(url)}&profile=work`;
window.location.href = link;
```

## Deep link or API?

| | Deep link | [SDK](../reference/sdk) |
|---|---|---|
| Needs the token | No | Yes |
| Needs DockPanda running | No, the OS starts it | Yes |
| Works from a remote web page | Yes | Not available: the SDK works only in pages DockPanda opened |
| Can return a panel ID, layout or events | No | Yes |
| Can do more than open a URL | No | Yes |

Use a deep link for a simple "open this in DockPanda" button. Use the API when you need panels, layout, shortcuts or events. A deep link can only open a web URL; it cannot read data or change settings.

## Safety

Unknown actions and any `url` that is not an absolute `http://` or `https://` URL are refused. The link never carries or needs the API token, and it can only open a web page.

## Platform status

The link is validated in the shared core on every platform. The installers register the `dockpanda` scheme on Windows, macOS and Linux, and the Android app declares it as an intent. Click behavior (browser prompts, cold start and already-running start) still has to be verified on each OS. Track it on [Tasks & roadmap](../project/tasks).
