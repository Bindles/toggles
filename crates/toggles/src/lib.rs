//! Feature flags for Rust, shaped like Ruby's [Flipper].
//!
//! A flag is off until a gate turns it on. Three gates exist:
//!
//! | Flipper | toggles |
//! |---|---|
//! | `Flipper.enable(:search)` | [`Toggles::enable`] |
//! | `Flipper.enable(:search, user)` | [`Toggles::enable_actor`] |
//! | `Flipper.enable_percentage_of_actors(:search, 10)` | [`Toggles::enable_percentage`] |
//! | `Flipper.enabled?(:search, user)` | [`Toggles::enabled`] |
//! | `Flipper.disable(:search)` | [`Toggles::disable`] |
//! | `Flipper.features` | [`Toggles::features`] |
//!
//! ```
//! use toggles::Toggles;
//!
//! # #[tokio::main]
//! # async fn main() -> Result<(), toggles::Error> {
//! let toggles = Toggles::default();
//! assert!(!toggles.enabled("search", None).await?);
//!
//! toggles.enable("search").await?;
//! assert!(toggles.enabled("search", None).await?);
//!
//! toggles.enable_actor("search", "user-42").await?;
//! assert!(toggles.enabled("search", Some("user-42")).await?);
//! # Ok(())
//! # }
//! ```
//!
//! Gates are checked in this order: the boolean gate, then the actor gate,
//! then the percentage gate. A percentage gate needs an actor, so an
//! anonymous request (`None`) sees only the boolean gate.
//!
//! [`Toggles::disable`] removes every gate, so the flag is off for everyone.
//!
//! [Flipper]: https://github.com/flippercloud/flipper

mod cached;
mod error;
mod file;
mod gate;
mod memory;
mod store;

pub use cached::Cached;
pub use error::Error;
pub use file::FileStore;
pub use gate::Gates;
pub use memory::MemoryStore;
pub use store::Store;

/// The feature flag handle an application shares.
///
/// `Toggles` is cheap to clone when the store is: [`MemoryStore`] and
/// [`FileStore`] hold their state in an `Arc`.
#[derive(Debug, Clone)]
pub struct Toggles<S = MemoryStore> {
    store: S,
}

impl Toggles<MemoryStore> {
    /// A set of flags held in memory. Nothing survives a restart.
    pub fn in_memory() -> Self {
        Self::new(MemoryStore::default())
    }
}

impl Default for Toggles<MemoryStore> {
    fn default() -> Self {
        Self::in_memory()
    }
}

impl<S: Store> Toggles<S> {
    /// Use an existing store. [`FileStore::open`] keeps flags across restarts.
    pub fn new(store: S) -> Self {
        Self { store }
    }

    /// The store behind these flags.
    pub fn store(&self) -> &S {
        &self.store
    }

    /// Is `flag` on for `actor`? `None` asks for an anonymous visitor.
    pub async fn enabled(&self, flag: &str, actor: Option<&str>) -> Result<bool, Error> {
        Ok(self.store.gates(flag).await?.enabled(flag, actor))
    }

    /// The gates of `flag`. All of them are closed for an unknown flag.
    pub async fn gates(&self, flag: &str) -> Result<Gates, Error> {
        self.store.gates(flag).await
    }

    /// Turn `flag` on for everyone.
    pub async fn enable(&self, flag: &str) -> Result<(), Error> {
        self.update(flag, |gates| gates.boolean = Some(true)).await
    }

    /// Turn `flag` off for everyone and remove every gate.
    pub async fn disable(&self, flag: &str) -> Result<(), Error> {
        self.store.remove(flag).await
    }

    /// Turn `flag` on for one actor id.
    pub async fn enable_actor(&self, flag: &str, actor: &str) -> Result<(), Error> {
        self.update(flag, |gates| {
            gates.actors.insert(actor.to_owned());
        })
        .await
    }

    /// Turn `flag` off for one actor id. Other actors keep their gates.
    pub async fn disable_actor(&self, flag: &str, actor: &str) -> Result<(), Error> {
        self.update(flag, |gates| {
            gates.actors.remove(actor);
        })
        .await
    }

    /// Turn `flag` on for a stable `percentage` of actors, from 0 to 100.
    ///
    /// The choice of actor depends on the flag name and the actor id, so the
    /// same actor always gets the same answer, and changing the percentage
    /// only adds or removes actors at the edge.
    pub async fn enable_percentage(&self, flag: &str, percentage: u8) -> Result<(), Error> {
        if percentage > 100 {
            return Err(Error::Percentage(percentage));
        }
        self.update(flag, |gates| gates.percentage = Some(percentage))
            .await
    }

    /// Remove the percentage gate. Other gates stay as they are.
    pub async fn disable_percentage(&self, flag: &str) -> Result<(), Error> {
        self.update(flag, |gates| gates.percentage = None).await
    }

    /// Every flag that has at least one gate, in sorted order.
    pub async fn features(&self) -> Result<Vec<String>, Error> {
        let mut flags = self.store.flags().await?;
        flags.sort();
        Ok(flags)
    }

    /// Remove `flag` and all of its gates.
    pub async fn remove(&self, flag: &str) -> Result<(), Error> {
        self.store.remove(flag).await
    }

    async fn update(&self, flag: &str, change: impl FnOnce(&mut Gates)) -> Result<(), Error> {
        let mut gates = self.store.gates(flag).await?;
        change(&mut gates);
        if gates.is_empty() {
            self.store.remove(flag).await
        } else {
            self.store.put(flag, gates).await
        }
    }
}

/// One erased handle to a set of flags.
///
/// An adapter that cannot be generic over the store holds a
/// `dyn FlagSource` instead. iron's `Application` keeps fixed fields, so
/// `toggles-iron` needs this trait rather than `Toggles<S>`.
#[async_trait::async_trait]
pub trait FlagSource: Send + Sync {
    /// Is `flag` on for `actor`? `None` asks for an anonymous visitor.
    async fn enabled(&self, flag: &str, actor: Option<&str>) -> Result<bool, Error>;
}

#[async_trait::async_trait]
impl<S: Store + 'static> FlagSource for Toggles<S> {
    async fn enabled(&self, flag: &str, actor: Option<&str>) -> Result<bool, Error> {
        Toggles::enabled(self, flag, actor).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn flags_start_off() {
        let toggles = Toggles::default();

        assert!(!toggles.enabled("search", None).await.unwrap());
        assert!(!toggles.enabled("search", Some("user-1")).await.unwrap());
        assert!(toggles.features().await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn the_boolean_gate_covers_everyone() {
        let toggles = Toggles::default();
        toggles.enable("search").await.unwrap();

        assert!(toggles.enabled("search", None).await.unwrap());
        assert!(toggles.enabled("search", Some("user-1")).await.unwrap());
        assert!(!toggles.enabled("other", None).await.unwrap());
    }

    #[tokio::test]
    async fn the_actor_gate_covers_one_actor() {
        let toggles = Toggles::default();
        toggles.enable_actor("search", "user-1").await.unwrap();

        assert!(toggles.enabled("search", Some("user-1")).await.unwrap());
        assert!(!toggles.enabled("search", Some("user-2")).await.unwrap());
        assert!(!toggles.enabled("search", None).await.unwrap());

        toggles.disable_actor("search", "user-1").await.unwrap();
        assert!(!toggles.enabled("search", Some("user-1")).await.unwrap());
    }

    #[tokio::test]
    async fn the_percentage_gate_is_stable_for_an_actor() {
        let toggles = Toggles::default();
        toggles.enable_percentage("search", 50).await.unwrap();

        let first = toggles.enabled("search", Some("user-7")).await.unwrap();
        for _ in 0..10 {
            assert_eq!(
                first,
                toggles.enabled("search", Some("user-7")).await.unwrap()
            );
        }
    }

    #[tokio::test]
    async fn zero_percent_is_off_and_a_hundred_is_on() {
        let toggles = Toggles::default();
        toggles.enable_percentage("search", 0).await.unwrap();
        assert!(!toggles.enabled("search", Some("user-7")).await.unwrap());

        toggles.enable_percentage("search", 100).await.unwrap();
        assert!(toggles.enabled("search", Some("user-7")).await.unwrap());
    }

    #[tokio::test]
    async fn the_percentage_gate_needs_an_actor() {
        let toggles = Toggles::default();
        toggles.enable_percentage("search", 100).await.unwrap();

        assert!(!toggles.enabled("search", None).await.unwrap());
    }

    #[tokio::test]
    async fn a_percentage_above_a_hundred_is_an_error() {
        let toggles = Toggles::default();

        assert!(matches!(
            toggles.enable_percentage("search", 101).await,
            Err(Error::Percentage(101))
        ));
    }

    #[tokio::test]
    async fn disabling_removes_every_gate() {
        let toggles = Toggles::default();
        toggles.enable("search").await.unwrap();
        toggles.enable_actor("search", "user-1").await.unwrap();
        toggles.enable_percentage("search", 50).await.unwrap();

        toggles.disable("search").await.unwrap();

        assert!(!toggles.enabled("search", None).await.unwrap());
        assert!(!toggles.enabled("search", Some("user-1")).await.unwrap());
        assert!(toggles.gates("search").await.unwrap().is_empty());
        assert!(toggles.features().await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn features_lists_every_gated_flag() {
        let toggles = Toggles::default();
        toggles.enable("search").await.unwrap();
        toggles.enable_actor("beta", "user-1").await.unwrap();
        toggles.enable_percentage("checkout", 10).await.unwrap();

        assert_eq!(
            toggles.features().await.unwrap(),
            vec!["beta", "checkout", "search"]
        );
    }

    #[tokio::test]
    async fn the_flag_source_sees_the_same_gates() {
        let toggles = Toggles::default();
        toggles.enable_actor("beta", "user-1").await.unwrap();

        let source: &dyn FlagSource = &toggles;

        assert!(source.enabled("beta", Some("user-1")).await.unwrap());
        assert!(!source.enabled("beta", Some("user-2")).await.unwrap());
        assert!(!source.enabled("beta", None).await.unwrap());
    }

    #[tokio::test]
    async fn a_file_store_survives_a_reopen() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("flags.json");

        {
            let toggles = Toggles::new(FileStore::open(&path).unwrap());
            toggles.enable("search").await.unwrap();
            toggles.enable_actor("beta", "user-1").await.unwrap();
            assert!(path.exists());
        }

        let reopened = Toggles::new(FileStore::open(&path).unwrap());
        assert!(reopened.enabled("search", None).await.unwrap());
        assert!(reopened.enabled("beta", Some("user-1")).await.unwrap());
        assert!(!reopened.enabled("beta", Some("user-2")).await.unwrap());
    }

    #[tokio::test]
    async fn a_missing_file_is_an_empty_store() {
        let dir = tempfile::tempdir().unwrap();
        let toggles = Toggles::new(FileStore::open(dir.path().join("new.json")).unwrap());

        assert!(toggles.features().await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn a_corrupt_file_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("flags.json");
        std::fs::write(&path, b"not json").unwrap();

        assert!(matches!(FileStore::open(path), Err(Error::Json(_))));
    }
}
