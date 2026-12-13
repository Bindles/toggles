# toggles-sqlx

A [`toggles`](https://github.com/Bindles/toggles) store on SQLite or Postgres,
through `sqlx` and its `Any` driver.

Flags survive a restart and are shared by every process that opens the same
database. One flag is one row plus zero or more actor rows.

Part of [#rustports](https://github.com/Bindles/bindles#rust-ports).

- [Install](#install)
- [Connect](#connect)
- [Schema](#schema)
- [Use](#use)
- [Transactions](#transactions)
- [SQLite and Postgres](#sqlite-and-postgres)
- [Production notes](#production-notes)
- [Tests](#tests)
- [Limits](#limits)

## Install

```toml
[dependencies]
toggles = { git = "https://github.com/Bindles/toggles" }
toggles-sqlx = { git = "https://github.com/Bindles/toggles" }
tokio = { version = "1", features = ["rt-multi-thread", "macros"] }
```

> **When the crate is published.** On crates.io the same dependency takes a version:
> `toggles-sqlx = "0.2.0"` instead of `git = "..."`. The exact
> lines to change are in the
> [release checklist](https://github.com/Bindles/bindles/blob/main/RELEASE.md).

Not on crates.io yet. Use the git dependency above.

The crate enables the `sqlx` features it needs: `runtime-tokio`, `any`,
`sqlite` and `postgres`. TLS is not enabled by default.

## Connect

```rust
use toggles::Toggles;
use toggles_sqlx::SqlStore;

let store = SqlStore::connect("sqlite://flags.db?mode=rwc").await?;
store.migrate().await?;

let flags = Toggles::new(store);
```

| URL | Database |
|---|---|
| `sqlite://flags.db?mode=rwc` | A file; `mode=rwc` creates it. |
| `sqlite::memory:` | In-memory, one connection. |
| `postgres://user:pass@host/db` | Postgres. |

Any other scheme is `Error::Store("unsupported database url: ...")` before a
connection is tried.

The pool has at most 5 connections. For a bigger service, build your own pool
and wrap it; 0.2.0 does not expose a pool builder.

## Schema

`migrate()` creates two tables when missing. Running it twice is fine.

```sql
CREATE TABLE IF NOT EXISTS toggles_flags (
  name        TEXT PRIMARY KEY,
  boolean     INTEGER NULL,          -- BOOLEAN on Postgres
  percentage  SMALLINT NULL CHECK (percentage BETWEEN 0 AND 100),
  updated_at  TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS toggles_actors (
  flag  TEXT NOT NULL REFERENCES toggles_flags(name) ON DELETE CASCADE,
  actor TEXT NOT NULL,
  PRIMARY KEY (flag, actor)
);
```

- One row per flag. `boolean` is `NULL`, `0` or `1` (SQLite) / `NULL` or
  `true`/`false` (Postgres).
- One row per actor, keyed by `(flag, actor)`.
- `ON DELETE CASCADE` removes the actors with the flag.
- `updated_at` is an RFC 3339 string.

The migrations are embedded in the binary, so a deploy does not ship `.sql`
files. Run `migrate()` at startup, before the first read.

No table is created for percentages; the column holds it.

## Use

```rust
use toggles::Toggles;

let flags = Toggles::new(store);

flags.enable("checkout").await?;
flags.enable_actor("checkout", "user-7").await?;
flags.enable_percentage("checkout", 25).await?;

let on = flags.enabled("checkout", Some("user-7")).await?;
```

Every write is a transaction in the store:

- `enable` upserts the flag row.
- `enable_actor` upserts the flag row, then inserts the actor.
- `enable_percentage` upserts the row with the new value.
- `remove` deletes the flag; the actors cascade.
- `gates` reads the row and its actors.
- `flags` selects every name that has a row.

A flag with no gates still has a row; `gates` returns empty gates, so the flag
is off. `remove` deletes it.

## Transactions

`SqlStore` does not expose a transaction handle. Each public call is its own
unit of work:

- Two writers to the same flag can interleave read-modify-write. For example,
  two `enable_actor` calls for different ids both succeed; two `disable` and
  `enable` calls can end in either order.
- If you need a multi-flag change, use one connection and SQL in your own
  transaction, or serialize the admin calls.

For a flag system, this is usually fine: changes are rare and human-driven.

## SQLite and Postgres

| Topic | SQLite | Postgres |
|---|---|---|
| URL | `sqlite://file?mode=rwc` | `postgres://...` |
| Boolean | `INTEGER 0/1` | `BOOLEAN` |
| Concurrency | One writer | Many writers |
| Hosts | One host | Many app servers |
| Tests | In memory, always run | Skip without `DATABASE_URL` |
| Best for | A single small service | A real deployment |

Use Postgres when more than one app server writes flags. SQLite on a network
file system is a bad idea: locking is not reliable there.

## Production notes

- **Reads hit the database.** Wrap `SqlStore` in
  `toggles::Cached::with_ttl(store, Duration::from_secs(5))` if a request must
  not wait on SQL. A change then takes up to the TTL to appear.
- **Migrate at startup.** One process should run it, or all of them; the
  statements are idempotent.
- **Back up the two tables.** They are small; a dump is cheap.
- **The admin API writes here.** Give it its own database user with rights on
  these two tables only.
- **Updated_at is text.** Parse it as RFC 3339 in your own queries.
- **Pool size.** 5 connections per process. Many processes can exhaust
  Postgres' connection limit; use a pooler.
- **SQLite file.** One writer, and a local disk. Not on NFS.

## Tests

```sh
cargo test -p toggles-sqlx
```

SQLite tests run always, in memory. Postgres tests skip unless `DATABASE_URL`
is set:

```sh
DATABASE_URL=postgres://postgres:postgres@127.0.0.1/toggles cargo test -p toggles-sqlx
```

They cover migrations, enable and disable, actors, percentage, removing with
cascade, listing, an unknown flag, and a round trip after a new pool.

## Limits

- No custom pool or connection options.
- No migration version table; only "create if missing".
- No audit columns beyond `updated_at`.
- No bulk read of every gate in one query; `gates` is per flag.
- No Redis or MySQL.

## License

MIT.
