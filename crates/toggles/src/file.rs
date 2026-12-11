use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use async_trait::async_trait;

use crate::{Error, Gates, MemoryStore, Store};

/// Flags in a JSON file. Every write replaces the file atomically, so a crash
/// leaves either the old file or the new one.
///
/// The file is small and read once at startup; writes use `std::fs`, so this
/// store suits development and small deployments rather than a busy server.
#[derive(Debug, Clone)]
pub struct FileStore {
    path: Arc<PathBuf>,
    memory: MemoryStore,
}

impl FileStore {
    /// Open `path`, creating an empty store when the file does not exist.
    ///
    /// A file that exists but does not parse is an error, not an empty store:
    /// losing every flag because of a typo would be worse than stopping.
    pub fn open(path: impl Into<PathBuf>) -> Result<Self, Error> {
        let path = path.into();
        let memory = match std::fs::read(&path) {
            Ok(bytes) => MemoryStore::from_map(serde_json::from_slice(&bytes)?),
            Err(error) if error.kind() == ErrorKind::NotFound => MemoryStore::default(),
            Err(error) => return Err(error.into()),
        };

        Ok(Self {
            path: Arc::new(path),
            memory,
        })
    }

    /// The file this store writes.
    pub fn path(&self) -> &Path {
        &self.path
    }

    fn persist(&self) -> Result<(), Error> {
        let bytes = serde_json::to_vec_pretty(&self.memory.snapshot())?;

        if let Some(parent) = self.path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }

        let temporary = self.path.with_extension("json.tmp");
        std::fs::write(&temporary, bytes)?;
        std::fs::rename(&temporary, &*self.path)?;
        Ok(())
    }
}

#[async_trait]
impl Store for FileStore {
    async fn gates(&self, flag: &str) -> Result<Gates, Error> {
        self.memory.gates(flag).await
    }

    async fn put(&self, flag: &str, gates: Gates) -> Result<(), Error> {
        self.memory.put(flag, gates).await?;
        self.persist()
    }

    async fn remove(&self, flag: &str) -> Result<(), Error> {
        self.memory.remove(flag).await?;
        self.persist()
    }

    async fn flags(&self) -> Result<Vec<String>, Error> {
        self.memory.flags().await
    }
}
