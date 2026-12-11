# toggles-axum

axum 0.8 middleware for [`toggles`](https://crates.io/crates/toggles). Hide a
route while its flag is off.

```rust
use axum::{middleware, routing::get, Router};
use toggles::Toggles;
use toggles_axum::{require_flag, RequireFlag};

async fn beta() -> &'static str { "beta" }
#[tokio::main]
async fn main() {
let toggles = Toggles::default();
let app: Router = Router::new()
    .route("/beta", get(beta))
    .route_layer(middleware::from_fn_with_state(
        RequireFlag::new(toggles, "beta"),
        require_flag,
    ));
let _ = app;
}
```

## Behaviour

- Flag on: the request continues.
- Flag off: `404 Not Found`. A hidden page looks like it does not exist.
- Store error: `500 Internal Server Error`. The error is not shown.

The actor id is read from the `x-toggle-actor` header, so an actor gate and a
percentage gate work per request. Change the header when your proxy already
sets one:

```rust,ignore
RequireFlag::new(toggles, "beta").actor_header(HeaderName::from_static("x-user-id"))
```

A missing header is an anonymous request. A percentage gate does not apply to
it, which is the core contract.

## Scope

Put the layer on the routes that need it, not on the whole app, or the admin API
and health checks become invisible when the flag is off.

MSRV 1.89, edition 2021, MIT.
