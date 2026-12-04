# Pair a website <Badge type="tip" text="new" />

By default only native clients (curl, the SDK under Node, your own desktop app) can call the Local API. Browsers are blocked. **Pairing** adds a website's origin to an allowlist so its pages may call the API with CORS and Private Network Access, still with the bearer token.

## Pair from the app

In the built-in shell, open **Local API → Paired websites** to add or remove an origin. The **wick** preset in the Add server dialog pairs your wick server's origin automatically when you save. The HTTP endpoints below do the same from code.

## What pairing allows

A paired dashboard that DockPanda itself opens (a shortcut with `dashboard: true`) also receives the API endpoint and token automatically; see [the dashboard bridge](./build-a-browser#the-dashboard-bridge).


- Requests that carry an `Origin` header are accepted only when that origin is paired. Any other origin gets `403 origin_not_allowed`.
- Requests without an `Origin` header (native clients) are unaffected.
- **The bearer token is still required for every operation.** Pairing does not replace authentication.
- Preflight `OPTIONS` requests from a paired origin are answered, including the Private Network Access header (`Access-Control-Allow-Private-Network: true`) when Chrome asks for it.

## Origin rules

An origin is a scheme and host (and optional port), nothing else. DockPanda normalizes what you send:

| Input | Stored as |
|---|---|
| `https://Wick.Example.com/` | `https://wick.example.com` |
| `https://wick.example.com:443` | `https://wick.example.com` |
| `https://wick.example.com/app` | rejected (path) |
| `https://wick.example.com?x=1` | rejected (query) |
| `https://user:pw@wick.example.com` | rejected (credentials) |
| `ftp://wick.example.com` | rejected (scheme) |

Duplicates are collapsed. Pairing `https://wick.example.com` does not pair any subdomain.

## `GET /v1/origins`

Lists the paired origins. Requires the bearer token.

```sh
curl -H "Authorization: Bearer $DOCKPANDA_TOKEN" http://127.0.0.1:19340/v1/origins
```

```json
{ "origins": ["https://wick.example.com"] }
```

## `PUT /v1/origins`

Replaces the whole list. Send every origin you want to keep; send an empty list to unpair everything.

```sh
curl -X PUT http://127.0.0.1:19340/v1/origins \
  -H "Authorization: Bearer $DOCKPANDA_TOKEN" \
  -H "Content-Type: application/json" \
  -d '{"origins":["https://wick.example.com"]}'
```

```json
{ "origins": ["https://wick.example.com"] }
```

| Status | Code | When |
|---|---|---|
| `200` | | List stored. The response is the normalized list. |
| `400` | `invalid_request` | Body is not `{ "origins": [...] }`. |
| `400` | `invalid_origin` | An entry is not a clean HTTP(S) origin. Nothing is stored. |
| `401` | `unauthorized` | Missing or invalid token. |

## Calling the API from a paired page

```js
const res = await fetch("http://127.0.0.1:19340/v1/windows", {
  method: "POST",
  headers: {
    Authorization: `Bearer ${token}`,
    "Content-Type": "application/json"
  },
  body: JSON.stringify({ url: "https://example.com" })
});
```

The browser sends a preflight first:

```http
OPTIONS /v1/windows HTTP/1.1
Origin: https://wick.example.com
Access-Control-Request-Method: POST
Access-Control-Request-Headers: authorization, content-type
Access-Control-Request-Private-Network: true
```

DockPanda replies `204` with:

```http
Access-Control-Allow-Origin: https://wick.example.com
Access-Control-Allow-Methods: GET, POST, PUT, PATCH, DELETE, OPTIONS
Access-Control-Allow-Headers: authorization, content-type, last-event-id
Access-Control-Allow-Private-Network: true
Access-Control-Max-Age: 600
Vary: Origin
```

## Security notes

- Pair only origins you trust with your local launcher. A paired page that also holds your token can open pages and read your shortcuts.
- Rotate the token in Local API settings to cut off all clients; remove an origin with `PUT /v1/origins` to cut off one site.
- A paired website still never gets shell access or other profiles' data.

## SDK

The SDK works the same in a paired page. Pass `baseUrl` if you changed the port. See [SDK](../reference/sdk).
