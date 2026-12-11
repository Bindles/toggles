use thiserror::Error;

/// What can go wrong while reading or writing flags.
#[derive(Debug, Error)]
pub enum Error {
    /// A store could not read or write its data.
    #[error("store error: {0}")]
    Store(String),

    /// The flag file could not be read or written.
    #[error("i/o error: {0}")]
    Io(#[from] std::io::Error),

    /// The flag file does not hold valid JSON.
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),

    /// A percentage outside 0..=100.
    #[error("a percentage must be from 0 to 100, got {0}")]
    Percentage(u8),
}
