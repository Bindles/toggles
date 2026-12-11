use async_trait::async_trait;

use crate::{Error, Gates};

/// Where a [`Toggles`](crate::Toggles) keeps its gates.
///
/// Implement this trait to store flags in a database, Redis or another
/// service. The trait is async because those stores are.
#[async_trait]
pub trait Store: Send + Sync {
    /// The gates of `flag`. Unknown flags return an empty [`Gates`].
    async fn gates(&self, flag: &str) -> Result<Gates, Error>;

    /// Replace the gates of `flag`.
    async fn put(&self, flag: &str, gates: Gates) -> Result<(), Error>;

    /// Remove `flag` and its gates. Unknown flags are not an error.
    async fn remove(&self, flag: &str) -> Result<(), Error>;

    /// Every flag that has gates, in any order.
    async fn flags(&self) -> Result<Vec<String>, Error>;
}
