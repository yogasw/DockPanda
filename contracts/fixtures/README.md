# Contract fixtures

Each `*.json` file is a scenario made of `steps`. Every client test replays the same files, so a Rust API test and the SDK test must agree on status, error code and body.

```json
{
  "steps": [
    {
      "auth": "none",
      "sdk": { "call": "shortcuts.open", "args": ["${shortcutId}"] },
      "request": { "method": "POST", "path": "/v1/shortcuts/${shortcutId}/open", "body": {} },
      "response": { "status": 200, "body": { "windowId": "win-test", "profile": "default" } },
      "capture": { "shortcutId": "id" }
    }
  ]
}
```

- `request` is what goes over HTTP under the loopback server. `auth: "none"` omits the bearer token.
- `sdk` names the client call (`call` is a dotted path on `DockPandaClient`) that must produce exactly that request.
- `response` is the expected status and JSON body. Bodies must match exactly (no extra or missing fields) except for matchers: `"$uuid"` (any UUID), `"$string"` (any non-empty string), `"$any"` (any value).
- `capture` stores `body.<path>` of the response under a name; later steps substitute `${name}` in `request`, `sdk.args`.
- The API test runs the requests against the router with a deterministic test backend (window `win-test`, layout revision 1). The SDK test feeds `response` to the client through a fake `fetch` and compares the request it sent and the value or error it produced.
