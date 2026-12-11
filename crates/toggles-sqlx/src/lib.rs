//! SQL stores for [`toggles`]: SQLite and Postgres through [`sqlx`].
//!
//! One schema serves both drivers. SQLite keeps its tables in a file, Postgres
//! in a database; the flag rows are the same.
//!
//! ```no_run
//! use toggles::Toggles;
//! use toggles_sqlx::SqlStore;
//!
//! # #[tokio::main]
//! # async fn main() -> Result<(), toggles::Error> {
//! let dir = tempfile::tempdir().unwrap();
//! let path = dir.path().join("flags.db");
//! let url = format!(
//!     "sqlite://{}?mode=rwc",
//!     path.display().to_string().replace('\\', "/")
//! );
//!
//! let store = SqlStore::connect(&url).await?;
//! store.migrate().await?;
//!
//! let toggles = Toggles::new(store);
//! toggles.enable("search").await?;
//! assert!(toggles.enabled("search", None).await?);
//! # Ok(())
//! # }
//! ```

mod schema;

use std::collections::BTreeSet;

use async_trait::async_trait;
use sqlx::any::AnyPoolOptions;
use sqlx::{AnyPool, Row};
use time::format_description::well_known::Rfc3339;
use time::OffsetDateTime;
use toggles::{Error, Gates, Store};

use schema::Driver;

/// Flags in the `toggles_flags` and `toggles_actors` tables.
#[derive(Clone)]
pub struct SqlStore {
    pool: AnyPool,
    driver: Driver,
}

impl SqlStore {
    /// Connect to `sqlite://...` or `postgres://...`.
    ///
    /// Any other scheme is an [`Error::Store`], before a connection is tried.
    pub async fn connect(url: &str) -> Result<Self, Error> {
        let driver = Driver::detect(url)
            .ok_or_else(|| Error::Store(format!("unsupported database url: {url}")))?;

        sqlx::any::install_default_drivers();

        let pool = AnyPoolOptions::new()
            .max_connections(5)
            .connect(url)
            .await
            .map_err(store)?;

        Ok(Self { pool, driver })
    }

    /// Create the two tables when they are missing. Running it twice is fine.
    pub async fn migrate(&self) -> Result<(), Error> {
        for statement in self.driver.migrations().split(';') {
            let statement = statement.trim();
            if statement.is_empty() {
                continue;
            }

            sqlx::query(statement)
                .execute(&self.pool)
                .await
                .map_err(store)?;
        }

        Ok(())
    }
}

#[async_trait]
impl Store for SqlStore {
    async fn gates(&self, flag: &str) -> Result<Gates, Error> {
        let row = sqlx::query("SELECT boolean, percentage FROM toggles_flags WHERE name = ?")
            .bind(flag)
            .fetch_optional(&self.pool)
            .await
            .map_err(store)?;

        let Some(row) = row else {
            return Ok(Gates::default());
        };

        // SQLite has no boolean type. Its column is INTEGER, which Any maps to
        // i64, so the stored 0 or 1 becomes a bool here. Postgres keeps BOOLEAN.
        let boolean: Option<bool> = match self.driver {
            Driver::Sqlite => row
                .try_get::<Option<i64>, _>("boolean")
                .map_err(store)?
                .map(|value| value != 0),
            Driver::Postgres => row.try_get("boolean").map_err(store)?,
        };
        let percentage: Option<i16> = row.try_get("percentage").map_err(store)?;

        let actors = sqlx::query("SELECT actor FROM toggles_actors WHERE flag = ? ORDER BY actor")
            .bind(flag)
            .fetch_all(&self.pool)
            .await
            .map_err(store)?
            .into_iter()
            .map(|row| row.try_get::<String, _>("actor").map_err(store))
            .collect::<Result<BTreeSet<String>, Error>>()?;

        Ok(Gates {
            boolean,
            actors,
            percentage: percentage.and_then(|value| u8::try_from(value).ok()),
        })
    }

    async fn put(&self, flag: &str, gates: Gates) -> Result<(), Error> {
        let now = OffsetDateTime::now_utc()
            .format(&Rfc3339)
            .map_err(|error| Error::Store(error.to_string()))?;

        let mut tx = self.pool.begin().await.map_err(store)?;

        sqlx::query(
            "INSERT INTO toggles_flags (name, boolean, percentage, updated_at)
             VALUES (?, ?, ?, ?)
             ON CONFLICT (name) DO UPDATE SET
               boolean = excluded.boolean,
               percentage = excluded.percentage,
               updated_at = excluded.updated_at",
        )
        .bind(flag)
        .bind(gates.boolean)
        .bind(gates.percentage.map(i16::from))
        .bind(now)
        .execute(&mut *tx)
        .await
        .map_err(store)?;

        sqlx::query("DELETE FROM toggles_actors WHERE flag = ?")
            .bind(flag)
            .execute(&mut *tx)
            .await
            .map_err(store)?;

        for actor in &gates.actors {
            sqlx::query("INSERT INTO toggles_actors (flag, actor) VALUES (?, ?)")
                .bind(flag)
                .bind(actor)
                .execute(&mut *tx)
                .await
                .map_err(store)?;
        }

        tx.commit().await.map_err(store)
    }

    async fn remove(&self, flag: &str) -> Result<(), Error> {
        let mut tx = self.pool.begin().await.map_err(store)?;

        // The foreign key has ON DELETE CASCADE, but SQLite does not enforce
        // foreign keys unless the connection turns them on, so both rows go.
        sqlx::query("DELETE FROM toggles_actors WHERE flag = ?")
            .bind(flag)
            .execute(&mut *tx)
            .await
            .map_err(store)?;

        sqlx::query("DELETE FROM toggles_flags WHERE name = ?")
            .bind(flag)
            .execute(&mut *tx)
            .await
            .map_err(store)?;

        tx.commit().await.map_err(store)
    }

    async fn flags(&self) -> Result<Vec<String>, Error> {
        sqlx::query_scalar::<_, String>("SELECT name FROM toggles_flags ORDER BY name")
            .fetch_all(&self.pool)
            .await
            .map_err(store)
    }
}

fn store(error: sqlx::Error) -> Error {
    Error::Store(error.to_string())
}
