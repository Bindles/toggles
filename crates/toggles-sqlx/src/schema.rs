//! The schema file each driver runs from `SqlStore::migrate`.

/// Which database a URL names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Driver {
    Sqlite,
    Postgres,
}

impl Driver {
    /// The driver a connection URL names, or `None` for any other scheme.
    pub(crate) fn detect(url: &str) -> Option<Self> {
        if url.starts_with("sqlite:") {
            Some(Self::Sqlite)
        } else if url.starts_with("postgres:") {
            Some(Self::Postgres)
        } else {
            None
        }
    }

    /// The statements that create the tables.
    pub(crate) fn migrations(self) -> &'static str {
        match self {
            Self::Sqlite => include_str!("../migrations/sqlite.sql"),
            Self::Postgres => include_str!("../migrations/postgres.sql"),
        }
    }
}
