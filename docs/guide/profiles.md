# Profiles

A profile is an isolated browsing identity: its own cookies, site storage and logins. DockPanda creates a `default` profile on first run.

## Why profiles

- Sign in to the same service with two accounts at the same time.
- Keep work and personal browsing apart.
- Give an integration its own profile so it never sees your other sessions.

## How they work

- Every profile has a **stable internal ID** (a UUID). Renaming a profile changes only its display name, so saved shortcuts and sessions are not broken.
- The core persists profile configuration separately from webview storage. The desktop host maps the profile ID to platform-specific webview storage.
- A site only ever sees the storage of the profile it was opened in. A page cannot read another profile's data and it never receives the API token.
- Names must be 1–64 characters and unique.

## Use profiles from the API

```sh
# List
curl -H "Authorization: Bearer $DOCKPANDA_TOKEN" http://127.0.0.1:19340/v1/profiles

# Create
curl -X POST http://127.0.0.1:19340/v1/profiles \
  -H "Authorization: Bearer $DOCKPANDA_TOKEN" \
  -H "Content-Type: application/json" \
  -d '{"name":"work"}'
```

Most endpoints take a profile by **display name** (`"profile": "work"`). When you leave it out, `default` is used. An unknown name returns `404 profile_not_found`.

See [Local API → Profiles](../reference/api#profiles) for the full contract.
