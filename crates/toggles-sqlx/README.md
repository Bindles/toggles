# toggles-sqlx

A [`toggles`](https://crates.io/crates/toggles) store on SQLite or Postgres,
through `sqlx` and its `Any` driver. Flags survive a restart and are shared by
every process that uses the same database.

```rust
use toggles::Toggles;
use toggles_sqlx::SqlStore;

#[tokio::main]
async fn main() -> Result<(), toggles::Error> {
let store = SqlStore::connect("sqlite://flags.db").await?;
store.migrate().await?;

let toggles = Toggles::new(store);
toggles.enable("search").await?;
Ok(())
}
```

## Features

| Feature | Driver | Url |
|---|---|---|
| `sqlite` | SQLite | `sqlite://flags.db` |
| `postgres` | Postgres | `postgres://user:pass@host/db` |

The default feature set is empty: pick the driver you use.

```toml
toggles-sqlx = { version = "0.1", features = ["sqlite"] }
```

## URLs

- Unix SQLite: `sqlite://flags.db` or `sqlite:///var/lib/app/flags.db`.
- Windows SQLite: `sqlite:C:/data/flags.db?mode=rwc`. Write it without `//`:
  `sqlite://C:/...` reads `C:` as a host and drops the drive letter.
- Add `?mode=rwc` when the file may not exist yet. sqlx does not create a
  missing database file without it.
- Postgres needs `postgres://` or `postgresql://`. Any other scheme is an
  `Error::Store` before a connection is tried.

## Schema

Two tables, created by `migrate()`; running it twice is safe.

```sql
CREATE TABLE IF NOT EXISTS toggles_flags (
  name        TEXT PRIMARY KEY,
  boolean     BOOLEAN NULL,
  percentage  SMALLINT NULL CHECK (percentage BETWEEN 0 AND 100),
  updated_at  TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS toggles_actors (
  flag  TEXT NOT NULL REFERENCES toggles_flags(name) ON DELETE CASCADE,
  actor TEXT NOT NULL,
  PRIMARY KEY (flag, actor)
);
```

`put` replaces the flag row and its actor set in one transaction, so a reader
never sees half a gate set. All SQL uses bound parameters.

SQLite stores the boolean as `INTEGER`; the store converts it, because the
`Any` driver cannot decode SQLite's `Bool` type. Postgres keeps a real
`BOOLEAN`.

## Tests

`cargo test -p toggles-sqlx --features sqlite` uses a temporary file. The
Postgres suite runs only when `TOGGLES_TEST_POSTGRES` is set:

```sh
TOGGLES_TEST_POSTGRES=postgres://localhost/toggles_test cargo test -p toggles-sqlx --features postgres
```

Without the variable it prints `skipped` and passes.

MSRV 1.89 (sqlx 0.8; sqlx 0.9 needs rustc 1.94), edition 2021, MIT.
