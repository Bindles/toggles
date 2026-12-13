# toggles

[![CI](https://github.com/Bindles/toggles/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/Bindles/toggles/actions/workflows/ci.yml)
Feature flags for Rust, shaped like [Flipper](https://www.flippercloud.io).

A flag is a name plus three gates: a boolean, an actor list and a percentage.
Memory, file, SQLite and Postgres stores. An axum guard, an iron adapter and a
JSON admin API. No external service is required.

Part of [#rustports](https://github.com/Bindles/bindles#rust-ports).

**Status:** 0.2.0. 47 tests. Format and clippy clean. SQLite tests run in
memory; Postgres tests skip without `DATABASE_URL`.

**Not on crates.io yet.** Until the first publish, depend on the git
repositories. The snippets below use git dependencies.

- [Why](#why)
- [Features](#features)
- [Install](#install)
- [Quick start](#quick-start)
- [Crates](#crates)
- [Flipper mapping](#flipper-mapping)
- [Gates](#gates)
- [API](#api)
- [Stores](#stores)
- [axum guard](#axum-guard)
- [Admin API](#admin-api)
- [iron](#iron)
- [Testing](#testing)
- [Demo](#demo)
- [Production notes](#production-notes)
- [Limits](#limits)
- [License](#license)

## Why

A feature flag should answer one question fast: is this feature on for this
actor? Most flag services answer it over the network, cost money, and make the
app depend on a vendor at request time. For a small team, a database row and a
cached read are enough.

This crate is that small layer:

- **Flipper's model.** Boolean, actor and percentage gates, with the same
  meanings as `Flipper.enable`, `enable_actor` and `enable_percentage_of_actors`.
- **Stable percentage buckets.** FNV-1a over `flag:actor`, so a rollout does
  not move an actor between processes or restarts.
- **Store choice.** Memory for tests, a JSON file for one host, SQLite or
  Postgres for a real deployment.
- **Framework glue.** Hide an axum route while its flag is off; read a flag in
  iron; change flags from a JSON API.

## Features

- Boolean gate: on for everyone, including anonymous visitors.
- Actor gate: an explicit allowlist, per flag.
- Percentage gate: a stable bucket from 0 to 100.
- Memory, file, cached and SQLx stores; the `Store` trait for your own.
- axum middleware: `404` when the flag is off, `500` when the store fails.
- JSON admin API with bearer auth and whole-gate replacement.
- iron adapter with one process-wide source.
- `FlagSource` trait for framework adapters.

Not in 0.2.0: a web UI, flag targeting rules, segments, scheduled rollout,
audit history, or a remote service.

## Install

```toml
[dependencies]
toggles = { git = "https://github.com/Bindles/toggles" }

# One store:
toggles-sqlx = { git = "https://github.com/Bindles/toggles" }  # SQLite or Postgres
# or use the built-in memory and file stores.

# Framework glue, optional:
toggles-axum = { git = "https://github.com/Bindles/toggles" }
toggles-admin = { git = "https://github.com/Bindles/toggles" }
# toggles-iron = { git = "https://github.com/Bindles/toggles" }
```

> **When the crate is published.** On crates.io the same dependency takes a version:
> `toggles = "0.2.0"` instead of `git = "..."`. The exact
> lines to change are in the
> [release checklist](https://github.com/Bindles/bindles/blob/main/RELEASE.md).

MSRV: Rust 1.89. Edition 2024.

## Quick start

```rust
use toggles::Toggles;

#[tokio::main]
async fn main() -> Result<(), toggles::Error> {
    let flags = Toggles::in_memory();

    flags.enable("new-checkout").await?;
    flags.enable_actor("new-checkout", "user-7").await?;
    flags.enable_percentage("recommendations", 15).await?;

    assert!(flags.enabled("new-checkout", None).await?);
    assert!(flags.enabled("new-checkout", Some("user-7")).await?);
    assert!(!flags.enabled("missing", None).await?);

    println!("{:?}", flags.features().await?);
    Ok(())
}
```

With a SQLite store:

```rust
use toggles::Toggles;
use toggles_sqlx::SqlStore;

let store = SqlStore::connect("sqlite://flags.db?mode=rwc").await?;
store.migrate().await?;
let flags = Toggles::new(store);
```

Flags survive a restart and every process that opens the same database sees
them.

## Crates

| Crate | What it gives you |
|---|---|
| [`toggles`](crates/toggles) | `Toggles`, `Gates`, `Store`, memory, file, cached stores. |
| [`toggles-sqlx`](crates/toggles-sqlx) | `SqlStore` on SQLite or Postgres. |
| [`toggles-axum`](crates/toggles-axum) | `RequireFlag` middleware. |
| [`toggles-admin`](crates/toggles-admin) | JSON admin router. |
| [`toggles-iron`](crates/toggles-iron) | Process-wide source, `enabled(ctx, flag)`, admin mount. |

Use the core crate alone if you only need a `bool` in a service.

## Flipper mapping

| Flipper | toggles | Notes |
|---|---|---|
| `Flipper.enable(:search)` | `flags.enable("search").await?` | Boolean gate. |
| `Flipper.disable(:search)` | `flags.disable("search").await?` | Clears the boolean gate; actors and percentage stay. |
| `Flipper.enable_actor(:search, user)` | `flags.enable_actor("search", "user-7").await?` | Adds one actor id. |
| `Flipper.disable_actor(:search, user)` | `flags.disable_actor(..).await?` | Removes one id. |
| `Flipper.enable_percentage_of_actors(:search, 10)` | `flags.enable_percentage("search", 10).await?` | Stable bucket. |
| `Flipper.disable_percentage_of_actors` | `flags.disable_percentage("search").await?` | Removes the percentage gate. |
| `Flipper.features` | `flags.features().await?` | Names with any gate. |
| `Flipper.enabled?(:search, user)` | `flags.enabled("search", Some(id)).await?` | `None` is anonymous. |
| `Flipper.remove(:search)` | `flags.remove("search").await?` | Deletes the flag. |

`disable` does not clear actors or percentage. That matches Flipper: the gates
are independent and any one can turn the flag on.

## Gates

A flag is on when **any** gate passes:

1. `boolean == true` → on for everyone, including anonymous.
2. Otherwise the actor is needed. No actor → off.
3. The actor is in `actors` → on.
4. The actor's bucket is below `percentage` → on.
5. Otherwise off.

```text
enabled = boolean
       || (actor && (actors.contains(actor) || bucket(flag, actor) < percentage))
```

`bucket` is FNV-1a of `flag:actor` modulo 100. It is stable across processes,
restarts and machines. The flag name is part of the key, so the same actor can
be in the first 10% of one flag and the last 10% of another.

| Percentage | Who sees it |
|---|---|
| 0 | Nobody (an actor gate can still allow one id) |
| 1 | About 1 in 100 actors |
| 50 | About half |
| 100 | Every actor, but not anonymous visitors |

An empty `Gates` means the flag does not exist: off for everyone.

## API

```rust
impl<S: Store> Toggles<S> {
    pub fn new(store: S) -> Self;
    pub async fn enabled(&self, flag: &str, actor: Option<&str>) -> Result<bool, Error>;
    pub async fn gates(&self, flag: &str) -> Result<Gates, Error>;
    pub async fn enable(&self, flag: &str) -> Result<(), Error>;
    pub async fn disable(&self, flag: &str) -> Result<(), Error>;
    pub async fn enable_actor(&self, flag: &str, actor: &str) -> Result<(), Error>;
    pub async fn disable_actor(&self, flag: &str, actor: &str) -> Result<(), Error>;
    pub async fn enable_percentage(&self, flag: &str, percentage: u8) -> Result<(), Error>;
    pub async fn disable_percentage(&self, flag: &str) -> Result<(), Error>;
    pub async fn features(&self) -> Result<Vec<String>, Error>;
    pub async fn remove(&self, flag: &str) -> Result<(), Error>;
    pub fn store(&self) -> &S;
}

impl Toggles<MemoryStore> {
    pub fn in_memory() -> Self;
}
```

`Toggles` is `Clone` when the store is. `enable_percentage` returns
`Error::Percentage` for a value over 100.

`Gates` is public and serializable:

```rust
pub struct Gates {
    pub boolean: Option<bool>,
    pub actors: BTreeSet<String>,
    pub percentage: Option<u8>,
}
```

`Gates::enabled(flag, actor)` is the pure check. It needs no store, which makes
it easy to test a rollout rule.

## Stores

| Store | Type | Persistence | Shared | Use |
|---|---|---|---|---|
| `MemoryStore` | `Toggles::in_memory()` | No | Clone shares | Tests, demos |
| `FileStore` | `FileStore::open(path)?` | JSON file | One host | Small app, one process |
| `Cached<S>` | `Cached::new(store)` | Wraps another | Yes | Cut reads to the database |
| `SqlStore` | `toggles_sqlx::SqlStore` | SQLite or Postgres | Yes | Real deployment |

### FileStore

```rust
let flags = Toggles::new(toggles::FileStore::open("flags.json")?);
```

One JSON object, written whole on every change. Fine for a handful of flags
and a single writer. Two processes writing the same file can lose a change.

### Cached

```rust
use std::time::Duration;
use toggles::{Cached, FileStore};

let store = Cached::with_ttl(FileStore::open("flags.json")?, Duration::from_secs(5));
let flags = Toggles::new(store);
```

`Cached::new` uses a 1-second TTL. A miss reads the inner store and remembers
the result. A write goes through and updates the entry. The cache is per
process, so a change in another process appears after the TTL.

### Your own store

Implement `Store`, four async methods:

```rust
async fn gates(&self, flag: &str) -> Result<Gates, Error>;
async fn put(&self, flag: &str, gates: Gates) -> Result<(), Error>;
async fn remove(&self, flag: &str) -> Result<(), Error>;
async fn flags(&self) -> Result<Vec<String>, Error>;
```

Unknown flags return an empty `Gates`. `put` replaces every gate. `remove` of an
unknown flag is not an error. `flags` returns names that have gates.

## axum guard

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

| Situation | Answer |
|---|---|
| Flag on | The route runs. |
| Flag off | `404 Not Found`, so the page looks absent. |
| Store error | `500 Internal Server Error`. |

The actor id comes from `x-toggle-actor` by default. Change it with
`.actor_header(HeaderName::from_static("x-user-id"))`. No header means an
anonymous request, so only the boolean gate applies.

Apply the layer to the routes that need it, not the whole app. A global layer
would depend on one flag for every route.

## Admin API

```rust
use toggles_admin::{Admin, Auth};

let app = Admin::new(flags, Auth::Bearer("change-me".into())).router();
```

| Method | Path | Body | Answer |
|---|---|---|---|
| GET | `/toggles` | — | `{"flags":[{name,enabled,gates}]}` |
| GET | `/toggles/{flag}` | — | `{name,gates}`, or `404` |
| PUT | `/toggles/{flag}` | `{boolean?, actors?, percentage?}` | `200` and the new gates |
| DELETE | `/toggles/{flag}` | — | `204` |

`PUT` replaces every gate of an existing flag. A missing field means `null` or
an empty list, not "keep the old value". An unknown flag is `404`. A body with
no gates (`{}`, `{"boolean":false}`) removes the flag; to keep a flag present
but off for everyone, send `{"percentage":0}`. Send the whole gate set:

```sh
curl -X PUT http://127.0.0.1:3000/toggles/checkout \
  -H 'Authorization: Bearer change-me' \
  -H 'Content-Type: application/json' \
  -d '{"boolean":true,"actors":["user-7"],"percentage":25}'
```

`percentage` over 100 or a malformed body answers `422`. A missing or wrong
token is `401`. The body limit is 64 KiB. `enable` and the other `Toggles`
methods create a flag; the admin API only replaces or removes one.

`Auth::Open` skips the token and logs a warning. Only use it on a private
network.

## iron

```rust
let flags = toggles::Toggles::in_memory();
toggles_iron::install(flags).unwrap();

// In a controller:
let on = toggles_iron::enabled(ctx, "beta").await?;
```

One source per process; the second `install` returns `AlreadyInstalled`. No
source means `false`, so a missing install hides a feature. The actor comes
from iron's session user. `mount_admin` puts the JSON admin routes on an iron
app.

## Testing

```sh
cargo test --workspace              # 47 tests
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check
```

Postgres tests skip unless `DATABASE_URL` points at a Postgres database. SQLite
tests use an in-memory database.

The tests cover the gate order, percentage stability, every store, the admin
routes and the axum `404`/`500` behaviour.

## Demo

```sh
cargo run -p axum-demo
```

The demo mounts two routes, one behind a flag, the admin API and a page that
turns the flag on. See `examples/axum-demo`.

## Production notes

- **Cache reads.** A SQLx read per request is a database round trip. Wrap the
  store in `Cached` with a TTL that matches how fast a flag must change.
- **Percentage rollouts grow.** The bucket is stable, so raising 10 to 20 keeps
  the first 10% and adds the next 10%. Lowering it removes actors.
- **Actor ids are strings.** Use the same id your auth layer uses, and keep it
  stable. A changed id enters a new bucket.
- **Anonymous is off.** A percentage or actor gate needs an actor. Use the
  boolean gate for a public launch.
- **Deletes are final.** `remove` drops every gate. There is no history and no
  undo.
- **Admin security.** Bearer token, TLS, private network. The API can turn any
  feature on or off.
- **File store.** One writer. For more than one process, use SQL.
- **SQLite.** Good for one host. For several app servers, use Postgres.

## Limits

| Not in 0.2.0 | Workaround |
|---|---|
| Web UI | Use the JSON admin API, or a small page over it. |
| Targeting rules | Combine actor ids and percentage in your code. |
| Scheduled changes | A cron job that calls the admin API. |
| Audit log | Log the admin calls in your proxy. |
| Flag groups or segments | One flag per feature. |
| Remote evaluation | Expose `enabled` over your own endpoint. |
| Shared cache invalidation | Short TTL, or read through `Cached`. |

The plan for 0.3: an audit table, a small HTML admin page, and a Redis store.

## License

MIT.
