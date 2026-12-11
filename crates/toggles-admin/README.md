# toggles-admin

A small JSON admin API for [`toggles`](https://crates.io/crates/toggles). It is
a plain axum router, so it mounts on an axum app or an iron app.

```rust
use axum::Router;
use toggles::Toggles;
use toggles_admin::{Admin, Auth};

let toggles = Toggles::default();
let admin = Admin::new(toggles, Auth::Bearer("change-me".into()));
let app: Router = Router::new().merge(admin.router());
let _ = app;
```

## Routes

| Method | Path | Body | Answer |
|---|---|---|---|
| GET | `/toggles` | — | `{"flags":[{"name":"x","enabled":true,"gates":{...}}]}` |
| GET | `/toggles/{flag}` | — | `{"name":"x","gates":{...}}` |
| PUT | `/toggles/{flag}` | `{"boolean":true,"percentage":10,"actors":["u1"]}` | `200` + gates |
| DELETE | `/toggles/{flag}` | — | `204` |

`PUT` replaces every gate. A missing field means `null` or an empty list, so it
is also how you turn a gate off.

`gates` is `{"boolean":true,"actors":["u1"],"percentage":10}` with empty or
null fields omitted.

## Auth

`Auth::Bearer(token)` requires `Authorization: Bearer <token>` on every route,
compared in constant time with `subtle`. A missing or wrong token is
`401 {"error":"unauthorized"}` with `WWW-Authenticate: Bearer`.

`Auth::Open` is explicit, needs a token-free caller, and logs one warning at
`warn` level when the `Admin` is built. Use it only behind another layer that
already authenticates.

## Errors

| Case | Answer |
|---|---|
| unknown flag on GET or PUT | `404 {"error":"unknown flag"}` |
| percentage above 100 | `422 {"error":"percentage must be from 0 to 100"}` |
| malformed JSON | `422 {"error":"invalid body"}` |
| body above 64 KiB | `413` |
| store failure | `500 {"error":"store error"}` |

A store failure is logged with `tracing`; the error text is not sent to the
caller. The token is never logged.

## Mount it on iron

```rust,ignore
let mut app = iron::Application::new("app");
toggles_iron::mount_admin(&mut app, admin);
```

## Scope

No cookies, so there is no CSRF surface. CORS and the outer auth layer are the
host's job. The API is JSON only; 0.2.0 ships no HTML dashboard.

MSRV 1.89, edition 2021, MIT.
