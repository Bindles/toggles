# toggles

Feature flags for Rust, shaped like Ruby's Flipper. This is the core crate. It
has no web dependency; add `toggles-axum`, `toggles-admin` or `toggles-sqlx`
when you need them.

```rust
use toggles::Toggles;

#[tokio::main]
async fn main() -> Result<(), toggles::Error> {
let toggles = Toggles::default();
assert!(!toggles.enabled("search", None).await?);

toggles.enable("search").await?;
assert!(toggles.enabled("search", Some("user-1")).await?);
Ok(())
}
```

## Gates

| Gate | Call | Applies to |
|---|---|---|
| boolean | `enable("x")` | everyone |
| actor | `enable_actor("x", "user-1")` | one actor id |
| percentage | `enable_percentage("x", 10)` | `bucket("x", actor) < 10` |

Checks run in that order. A percentage gate needs an actor, so an anonymous
request (`None`) sees only the boolean gate. `disable` removes every gate.

The bucket is FNV-1a over `flag + ":" + actor`, modulo 100. It is stable across
processes and restarts, so two servers agree without shared state.

## Stores

| Store | Persists | Use |
|---|---|---|
| `MemoryStore` | no | tests, examples |
| `FileStore` | one JSON file, atomic rename | one process, small apps |
| `Cached<S>` | no, 30 s TTL | wrap a slow store |

```rust
use toggles::{FileStore, Toggles};

fn main() -> Result<(), toggles::Error> {
let toggles = Toggles::new(FileStore::open("flags.json")?);
Ok(())
}
```

`FileStore::open` creates the file on the first write. A corrupt file is
`Error::Json`, not a silent empty store.

Implement `Store` for a database or a service. The trait has four async methods
and requires `Send + Sync`; every store ships as a separate crate so the core
stays small.

## API

```rust,ignore
Toggles::new(store)                    Toggles::default()
toggles.enabled(flag, actor)           toggles.gates(flag)
toggles.enable(flag)                   toggles.disable(flag)
toggles.enable_actor(flag, actor)      toggles.disable_actor(flag, actor)
toggles.enable_percentage(flag, 0..=100)
toggles.disable_percentage(flag)       toggles.features()
toggles.remove(flag)                   toggles.store()
```

`FlagSource` is one erased handle (`enabled` only) for adapters that cannot be
generic over the store.

MSRV 1.89, edition 2021, MIT.
