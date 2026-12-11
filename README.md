# toggles

[![CI](https://github.com/Bindles/toggles/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/Bindles/toggles/actions/workflows/ci.yml)
[![crates.io](https://img.shields.io/crates/v/toggles.svg)](https://crates.io/crates/toggles)

Feature flags for Rust, shaped like Ruby's [Flipper](https://github.com/flippercloud/flipper).

[Website](https://bindles-rust-ports-qr8ppo.freebuff.site/toggles) ·
[Source](https://github.com/Bindles/toggles) ·
[Blog: flags without a service](https://bindles-rust-ports-qr8ppo.freebuff.site/blog/flags-without-a-service)

A flag is off until a gate turns it on. Three gates exist: a boolean, a list of
actors, and a stable percentage of actors. The core crate has no web
dependency, so the same flags work in axum, iron and plain workers.

```rust
use toggles::Toggles;

#[tokio::main]
async fn main() -> Result<(), toggles::Error> {
let toggles = Toggles::default();             // in memory; see FileStore below
toggles.enable("search").await?;              // on for everyone
toggles.enable_actor("beta", "user-42").await?;   // one actor
toggles.enable_percentage("checkout", 10).await?; // 10% of actors

if toggles.enabled("beta", Some("user-42")).await? {
    // show the new page
}
Ok(())
}
```

| Rails Flipper | toggles |
|---|---|
| `Flipper.enable(:x)` | `toggles.enable("x")` |
| `Flipper.enable(:x, user)` | `toggles.enable_actor("x", "user-id")` |
| `Flipper.enable_percentage_of_actors(:x, 10)` | `toggles.enable_percentage("x", 10)` |
| `Flipper.enabled?(:x, user)` | `toggles.enabled("x", Some("user-id"))` |
| `Flipper.disable(:x)` | `toggles.disable("x")` |
| `Flipper.features` | `toggles.features()` |

## Crates

| Crate | What it adds |
|---|---|
| [`toggles`](crates/toggles) | Core: gates, `MemoryStore`, `FileStore`, `Cached` |
| [`toggles-axum`](crates/toggles-axum) | `require_flag` middleware for axum 0.8 |
| [`toggles-sqlx`](crates/toggles-sqlx) | SQLite and Postgres store on sqlx |
| [`toggles-admin`](crates/toggles-admin) | Bearer-protected JSON admin API |

`toggles-iron` (in this repo, not published) adds a process handle, a
controller helper and the admin router for [iron](https://github.com/Bindles/iron).

## Stores

- `MemoryStore` (default): per process, cleared on restart.
- `FileStore`: one JSON file, written atomically, survives restarts.
- `SqlStore` (`toggles-sqlx`): SQLite or Postgres, shared by many processes.
- `Cached<S>`: TTL cache in front of any store, 30 s by default.

Implement `Store` for anything else. The trait has four async methods:
`gates`, `put`, `remove`, `flags`.

```rust
use std::time::Duration;
use toggles::{Cached, FileStore, Toggles};

fn main() -> Result<(), toggles::Error> {
let store = Cached::with_ttl(FileStore::open("flags.json")?, Duration::from_secs(5));
let toggles = Toggles::new(store);
let _ = toggles;
Ok(())
}
```

## In an axum app

```rust,ignore
use axum::{middleware, routing::get, Router};
use toggles::Toggles;
use toggles_axum::{require_flag, RequireFlag};

let toggles = Toggles::default();
let app = Router::new()
    .route("/beta", get(beta))
    .route_layer(middleware::from_fn_with_state(
        RequireFlag::new(toggles, "beta"),
        require_flag,
    ));
```

A request for a route whose flag is off gets `404`, so a hidden page looks
like it does not exist. See [`crates/toggles-axum`](crates/toggles-axum).

## Admin API

`toggles-admin` serves `GET/PUT/DELETE /toggles[/{flag}]` as JSON behind
`Authorization: Bearer <token>`. `Auth::Open` is explicit and logs a warning.
See [`crates/toggles-admin`](crates/toggles-admin).

## Why another flag crate

Most Rust flag crates bind you to a vendor or to one web framework. `toggles`
keeps Flipper's small model, keeps the core free of HTTP, and lets the store be
the seam. The percentage gate hashes `flag:actor` with FNV-1a, so two processes
agree without shared state, and raising a percentage only adds actors.

## Status

0.2.0. Core, axum middleware, SQL store, admin API, iron adapter and a demo.
55 tests plus doc tests, format and clippy clean. MSRV 1.89, edition 2021, MIT.

The crate name `iron` on crates.io belongs to an unrelated, unmaintained
framework, so `toggles-iron` stays a path or git dependency until iron has a
crates.io name.

## Laravel

`toggles` ships no laravel-rust adapter on purpose. laravel-rust 0.3 already has
`feature` with `#[flag]`, `HasFeatures`, `RequireFeature` and stores; a second
flag store would split state. Use laravel's `feature` inside a laravel app and
`toggles` in axum and iron apps.

## License

MIT.
