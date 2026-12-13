# toggles

Flipper-shaped feature flags for Rust.

Three gates per flag: a boolean, an actor list and a percentage. The core crate
ships memory, file and cached stores, plus the `Store` trait for anything else.
No framework and no service.

Part of [#rustports](https://github.com/Bindles/bindles#rust-ports).

- [Install](#install)
- [Model](#model)
- [Gates](#gates)
- [Percentage](#percentage)
- [API](#api)
- [Stores](#stores)
- [FlagSource](#flagsource)
- [Errors](#errors)
- [Tests](#tests)
- [Limits](#limits)

## Install

```toml
[dependencies]
toggles = { git = "https://github.com/Bindles/toggles" }
```

> **When the crate is published.** On crates.io the same dependency takes a version:
> `toggles = "0.2.0"` instead of `git = "..."`. The exact
> lines to change are in the
> [release checklist](https://github.com/Bindles/bindles/blob/main/RELEASE.md).

Not on crates.io yet. Use the git dependency above.

The crate is async, with `async-trait` and `serde`. It does not bring a web
framework or a database.

## Model

| Part | Type | Meaning |
|---|---|---|
| A flag | name plus `Gates` | A feature, by string name. |
| Gates | `Gates` | Boolean, actors and percentage. |
| The handle | `Toggles<S>` | Reads and writes through a store. |
| The store | `Store` | Where the gates live. |

`Toggles` is `Clone` when the store is, so one value can serve an app and an
admin router.

## Gates

```rust
use toggles::Gates;

let gates = Gates {
    boolean: Some(true),
    ..Gates::default()
};

assert!(gates.enabled("checkout", None));
```

The check, in order:

1. `boolean == Some(true)` → on, for everyone.
2. No actor → off.
3. Actor in `actors` → on.
4. `bucket(flag, actor) < percentage` → on.
5. Off.

Consequences:

- A boolean flag is on for anonymous visitors.
- A percentage of 100 turns the flag on for every actor, but not for anonymous
  visitors.
- An actor in the list is on even with `percentage = 0`.
- `disable` clears only the boolean gate; actors and percentage can still turn
  the flag on.
- Empty gates mean off. A flag that was removed and a flag that never existed
  look the same to `enabled`.

## Percentage

`bucket(flag, actor)` is FNV-1a of `flag:actor` modulo 100. It returns 0–99.

- Stable across processes, restarts and hosts. No random seed.
- Depends on the flag name, so one actor is not in the same bucket for every
  flag.
- Raising the percentage keeps the actors already in, and adds the next bucket.
- Lowering it removes actors. Their later traffic is off.

Example: `percentage = 15` means actors with a bucket of 0 through 14. About
15% of ids, not exactly 15 of 100 requests. A repeated actor always gets the
same answer.

## API

| Method | Returns | Notes |
|---|---|---|
| `Toggles::in_memory()` | `Toggles<MemoryStore>` | Tests and demos. |
| `Toggles::new(store)` | `Toggles<S>` | Any store. |
| `enabled(flag, actor)` | `Result<bool, Error>` | The main read. |
| `gates(flag)` | `Result<Gates, Error>` | Empty when unknown. |
| `enable(flag)` | `Result<(), Error>` | Sets boolean true. Creates the flag. |
| `disable(flag)` | `Result<(), Error>` | Sets boolean false; keeps the rest. |
| `enable_actor(flag, id)` | `Result<(), Error>` | Adds one id. |
| `disable_actor(flag, id)` | `Result<(), Error>` | Removes one id. |
| `enable_percentage(flag, n)` | `Result<(), Error>` | 0–100; `101` is an error. |
| `disable_percentage(flag)` | `Result<(), Error>` | Removes the percentage. |
| `features()` | `Result<Vec<String>, Error>` | Names with any gate. |
| `remove(flag)` | `Result<(), Error>` | Drops the flag. Unknown is fine. |
| `store()` | `&S` | Borrow the store. |

Every write is read-modify-write inside the store, so two writers can race on
the same flag. For a counter-like pattern, use the admin API or serialize
writes.

A full example:

```rust
use toggles::Toggles;

let flags = Toggles::in_memory();

flags.enable("search").await?;
flags.enable_actor("search", "user-7").await?;
flags.enable_percentage("search", 25).await?;

let on = flags.enabled("search", Some("user-7")).await?;
let gates = flags.gates("search").await?;

assert!(on);
assert_eq!(gates.percentage, Some(25));
assert!(flags.features().await?.contains(&"search".to_owned()));

flags.disable("search").await?;
assert!(!flags.enabled("search", None).await?);
```

## Stores

### MemoryStore

```rust
let flags = Toggles::in_memory();
```

A `RwLock<HashMap>` behind the trait. Clone the `Toggles` to share it. No
persistence; a drop loses every flag.

### FileStore

```rust
let flags = Toggles::new(toggles::FileStore::open("flags.json")?);
```

The file is one JSON object from flag name to gates. Each write replaces the
whole file. `open` creates the file when missing and loads the existing flags.

- One writer at a time. Two processes can lose a change.
- Writes are not atomic across a crash; keep a backup or use SQL.
- Good for one small service and a handful of flags.

### Cached

```rust
use std::time::Duration;
use toggles::{Cached, FileStore};

let store = Cached::with_ttl(FileStore::open("flags.json")?, Duration::from_secs(5));
let flags = Toggles::new(store);
```

`Cached::new(inner)` uses a 1-second TTL. A read for a flag with no fresh entry
goes to the inner store. A write goes through and refreshes the entry. The
cache is per process; another process sees a change after the TTL.

### Your own store

`Store` has four methods:

```rust
async fn gates(&self, flag: &str) -> Result<Gates, Error>;
async fn put(&self, flag: &str, gates: Gates) -> Result<(), Error>;
async fn remove(&self, flag: &str) -> Result<(), Error>;
async fn flags(&self) -> Result<Vec<String>, Error>;
```

Rules:

- `gates` of an unknown flag is `Ok(Gates::default())`, not an error.
- `put` replaces the whole `Gates`, not a merge.
- `remove` of an unknown flag is `Ok(())`.
- `flags` lists every flag with gates; order does not matter.

Keep `gates` fast. It runs on every flagged request unless you add `Cached`.

## FlagSource

`FlagSource` is the adapter trait for frameworks that need an object-safe
source. iron uses it: one source per process, then
`toggles_iron::enabled(ctx, flag)`. You can implement it for your own wrapper
around `Toggles<S>`.

`Toggles<S>` implements `FlagSource` when the store allows it, so most apps do
not need to write an adapter.

## Errors

```rust
pub enum Error {
    Store(String),
    Io(std::io::Error),
    Json(serde_json::Error),
    Percentage(u8),
}
```

| Variant | Cause |
|---|---|
| `Store` | The store failed; the message says where. |
| `Io` | A file read or write failed. |
| `Json` | The flag file is not valid JSON. |
| `Percentage` | A percentage above 100. |

`Error` is `thiserror`-based, so `?` and `source()` work.

## Tests

```sh
cargo test -p toggles
```

The tests cover:

- the gate order: boolean, actor, percentage, anonymous.
- bucket stability: same input, same output; flag name changes the bucket.
- percentage edges: 0, 100, 101.
- every method on the memory store.
- file round trip, missing file, bad JSON.
- cache hits, misses and TTL expiry.
- unknown flags and removing twice.

## Limits

- One process per file store.
- No atomic multi-flag update.
- No history or audit.
- No segments, rules or user attributes beyond an id.
- A percentage applies to actors only.

## License

MIT.
