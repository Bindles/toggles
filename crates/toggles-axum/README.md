# toggles-axum

axum 0.8 middleware for [`toggles`](https://github.com/Bindles/toggles).

Hide a route while its flag is off. A hidden route answers `404`, so it looks
like it does not exist. A store failure answers `500`, so an outage does not
silently hide a feature or silently show it.

Part of [#rustports](https://github.com/Bindles/bindles#rust-ports).

- [Install](#install)
- [Use](#use)
- [Actor](#actor)
- [Answers](#answers)
- [Scope](#scope)
- [Examples](#examples)
- [Tests](#tests)
- [Limits](#limits)

## Install

```toml
[dependencies]
toggles = { git = "https://github.com/Bindles/toggles" }
toggles-axum = { git = "https://github.com/Bindles/toggles" }
axum = "0.8"
tokio = { version = "1", features = ["rt-multi-thread", "macros"] }
```

> **When the crate is published.** On crates.io the same dependency takes a version:
> `toggles-axum = "0.2.0"` instead of `git = "..."`. The exact
> lines to change are in the
> [release checklist](https://github.com/Bindles/bindles/blob/main/RELEASE.md).

Not on crates.io yet. Use the git dependency above.

## Use

```rust
use axum::{middleware, routing::get, Router};
use toggles::Toggles;
use toggles_axum::{require_flag, RequireFlag};

let flags = Toggles::in_memory();

let app: Router = Router::new()
    .route("/beta", get(|| async { "beta" }))
    .route_layer(middleware::from_fn_with_state(
        RequireFlag::new(flags, "beta"),
        require_flag,
    ));
```

`RequireFlag::new` stores the `Toggles` and the flag name. The middleware reads
the actor from a header, asks the store, and either calls the next layer or
answers.

A whole router:

```rust
let admin: Router = Router::new()
    .route("/admin/users", get(users))
    .route_layer(middleware::from_fn_with_state(
        RequireFlag::new(flags.clone(), "admin-v2"),
        require_flag,
    ));
```

Do this per route group. Do not put one flag in front of every route.

## Actor

| Header | Value | Meaning |
|---|---|---|
| `x-toggle-actor` | a user id | Default actor source. |
| any header you choose | a user id | Set with `.actor_header(..)`. |

```rust
use axum::http::HeaderName;

let guard = RequireFlag::new(flags, "beta")
    .actor_header(HeaderName::from_static("x-user-id"));
```

- No header → anonymous. Only the boolean gate can pass.
- An empty header counts as absent.
- The header is not verified. A client can claim any actor id, so do not use a
  percentage gate as a security boundary. Use it for rollout, not access
  control. For access control, check the session you already trust and pass
  that id.

## Answers

| Case | Status | Body |
|---|---|---|
| Flag on | next layer | The route's own answer. |
| Flag off | `404` | `Not Found` |
| Store error | `500` | `Internal Server Error` |

`404` is deliberate: it does not reveal that a hidden feature exists. If you
prefer `403`, wrap the middleware and map the response, or check `enabled`
inside the handler.

## Scope

`route_layer` runs only for matched routes. A request to a path with no route
never reaches the middleware, so it already gets `404`.

`layer` on the whole `Router` runs for every request, including unmatched
paths. Use `route_layer` unless you mean the whole app.

The middleware is async and holds no lock across the store call. A slow store
slows the request; put `Cached` in front of SQL if that matters.

## Examples

A flag that is on for 10% of actors:

```rust
let flags = toggles::Toggles::in_memory();
flags.enable_percentage("new-search", 10).await?;

let app = axum::Router::new()
    .route("/search/v2", axum::routing::get(|| async { "v2" }))
    .route_layer(axum::middleware::from_fn_with_state(
        toggles_axum::RequireFlag::new(flags, "new-search"),
        toggles_axum::require_flag,
    ));
```

A public route behind a boolean gate:

```rust
let flags = toggles::Toggles::in_memory();
flags.enable("holiday-banner").await?;

let app = axum::Router::new()
    .route("/holiday", axum::routing::get(|| async { "sale" }))
    .route_layer(axum::middleware::from_fn_with_state(
        toggles_axum::RequireFlag::new(flags, "holiday-banner"),
        toggles_axum::require_flag,
    ));
```

## Tests

```sh
cargo test -p toggles-axum
```

The tests build a router, call it with `tower::ServiceExt::oneshot`, and check:

- an on flag reaches the handler.
- an off flag answers `404`.
- a missing actor header on a percentage flag answers `404`.
- an actor header in the bucket reaches the handler.
- a store failure answers `500`.
- a custom actor header is read.

## Limits

- One flag per layer. Chain layers for two flags.
- No per-route message or redirect.
- No access-control semantics; the actor header is not trusted.
- No cache of its own; add `Cached` to the store.

## License

MIT.
