# toggles-admin

A small JSON admin API for [`toggles`](https://github.com/Bindles/toggles).

It is a plain axum router, so it mounts on an axum app or an iron app. Every
route needs a bearer token. Whole-gate replacement keeps the semantics simple:
a `PUT` is the complete new state of one flag.

Part of [#rustports](https://github.com/Bindles/bindles#rust-ports).

- [Install](#install)
- [Mount](#mount)
- [Routes](#routes)
- [Payloads](#payloads)
- [Status codes](#status-codes)
- [Examples](#examples)
- [Auth](#auth)
- [Security](#security)
- [Tests](#tests)
- [Limits](#limits)

## Install

```toml
[dependencies]
toggles = { git = "https://github.com/Bindles/toggles" }
toggles-admin = { git = "https://github.com/Bindles/toggles" }
axum = "0.8"
tokio = { version = "1", features = ["rt-multi-thread", "macros"] }
```

> **When the crate is published.** On crates.io the same dependency takes a version:
> `toggles-admin = "0.2.0"` instead of `git = "..."`. The exact
> lines to change are in the
> [release checklist](https://github.com/Bindles/bindles/blob/main/RELEASE.md).

Not on crates.io yet. Use the git dependency above.

## Mount

```rust
use toggles::Toggles;
use toggles_admin::{Admin, Auth};

let flags = Toggles::in_memory();
let app = axum::Router::new()
    .merge(Admin::new(flags, Auth::Bearer("change-me".into())).router());
```

The router is stateless once built. Nest it under a prefix if you like:

```rust
let app = axum::Router::new()
    .nest("/admin", Admin::new(flags, Auth::Bearer("change-me".into())).router());
```

Then the list is `/admin/toggles`.

## Routes

| Method | Path | Body | Answer |
|---|---|---|---|
| GET | `/toggles` | — | Every flag with its gates. |
| GET | `/toggles/{flag}` | — | One flag with its gates. |
| PUT | `/toggles/{flag}` | `{boolean?, actors?, percentage?}` | `200` and the new gates. |
| DELETE | `/toggles/{flag}` | — | `204 No Content`. |

The body limit is 64 KiB. These routes read and write only flags.

## Payloads

`GET /toggles`:

```json
{
  "flags": [
    {
      "name": "checkout",
      "enabled": true,
      "gates": {
        "boolean": true,
        "actors": ["user-7"],
        "percentage": 25
      }
    },
    {
      "name": "search",
      "enabled": false,
      "gates": {}
    }
  ]
}
```

`enabled` is the answer for an anonymous visitor. It is `true` only when the
boolean gate is on.

`GET /toggles/{flag}`:

```json
{
  "name": "checkout",
  "gates": {
    "boolean": true,
    "actors": ["user-7"],
    "percentage": 25
  }
}
```

`PUT` replaces **every** gate of a flag that already exists:

```json
{"boolean": true, "actors": ["user-7", "user-9"], "percentage": 25}
```

- A missing `boolean` becomes `null`.
- A missing `actors` becomes an empty list.
- A missing `percentage` becomes `null`.
- An unknown field is ignored.
- `percentage` must be 0–100.
- An unknown flag is `404`. `PUT` replaces; it never creates.
- A body whose gates are all empty removes the flag. The core has no separate
  “flag exists but is off” state: a flag with no gates is off and is not listed.

Consequences:

- `{}` or `{"boolean":false}` removes the flag.
- To keep a flag off for everyone but still present, send
  `{"percentage":0}`. No actor passes, and the flag stays in the list.
- To change only the actors, send `boolean` and `percentage` too, or they are
  lost.

## Status codes

| Status | When |
|---|---|
| 200 | `GET` found the flag, or `PUT` replaced its gates. |
| 204 | `DELETE` succeeded, including an unknown flag. |
| 401 | Missing or wrong bearer token. |
| 404 | `GET` or `PUT` of an unknown flag. |
| 422 | Percentage above 100, or a body that is not the expected JSON. |
| 500 | The store failed. |

`DELETE` is idempotent. `PUT` requires the flag to exist; a new flag is made
through `Toggles::enable` or the demo, not through this API.

## Examples

```sh
TOKEN=change-me
BASE=http://127.0.0.1:3000

# List every flag.
curl -s -H "Authorization: Bearer $TOKEN" "$BASE/toggles" | jq .

# Turn an existing flag on for everyone. 200, with the new gates.
curl -s -X PUT "$BASE/toggles/checkout" \
  -H "Authorization: Bearer $TOKEN" -H 'Content-Type: application/json' \
  -d '{"boolean":true}'

# A 10% rollout, with two ids always on.
curl -s -X PUT "$BASE/toggles/search" \
  -H "Authorization: Bearer $TOKEN" -H 'Content-Type: application/json' \
  -d '{"actors":["user-7","user-9"],"percentage":10}'

# Remove a flag and its gates. 204.
curl -s -o /dev/null -w '%{http_code}\n' -X DELETE "$BASE/toggles/search" \
  -H "Authorization: Bearer $TOKEN"
```

A small deploy script can use these calls to set the flags for an environment.

## Auth

| Variant | Effect |
|---|---|
| `Auth::Bearer(token)` | Requires `Authorization: Bearer <token>` on every route. |
| `Auth::Open` | No check. Logs a warning when the admin is built. |

The compare is constant-time. There is one token and no user model. For several
operators, put an auth proxy in front and give each operator a proxy identity.

The token is not hashed and lives in memory. Read it from an environment
variable at startup; do not commit it.

## Security

- Bearer token over TLS only.
- Keep the admin router on a private network or a separate port.
- The API can enable any feature for any user. Treat it as an admin surface.
- No CSRF protection is needed for a bearer header from a non-browser client,
  but a browser page must not hold the token.
- The `Open` variant is for a local demo. Never expose it.
- Audit changes at your proxy: method, path, status and operator.

## Tests

```sh
cargo test -p toggles-admin
```

The tests use `MemoryStore` and `tower::ServiceExt::oneshot`. They check:

- `GET /toggles` returns every flag and its gates.
- `GET` of an unknown flag returns `404`.
- `PUT` replaces every gate and returns `200` with the new gates.
- A missing actor list clears the old actors.
- `PUT` of an unknown flag returns `404`.
- A gate set that is empty removes the flag.
- `percentage = 101` returns `422`.
- `DELETE` removes the flag and is idempotent.
- A missing and a wrong token return `401`.
- `Auth::Open` allows the call.

## Limits

- No PATCH and no create through `PUT`; `PUT` is whole-gate only.
- No history or audit table.
- One bearer token.
- No rate limit; put one at the proxy.
- No HTML UI.

## License

MIT.
