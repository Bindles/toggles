use std::collections::HashMap;
use std::sync::{Arc, RwLock, RwLockReadGuard};

use async_trait::async_trait;

use crate::{Error, Gates, Store};

/// Flags held in memory. Clones share the same map, and a restart clears it.
#[derive(Debug, Clone, Default)]
pub struct MemoryStore {
    gates: Arc<RwLock<HashMap<String, Gates>>>,
}

impl MemoryStore {
    pub(crate) fn from_map(gates: HashMap<String, Gates>) -> Self {
        Self {
            gates: Arc::new(RwLock::new(gates)),
        }
    }

    pub(crate) fn snapshot(&self) -> HashMap<String, Gates> {
        self.read().clone()
    }

    fn read(&self) -> RwLockReadGuard<'_, HashMap<String, Gates>> {
        self.gates.read().unwrap_or_else(|error| error.into_inner())
    }

    fn write(&self) -> std::sync::RwLockWriteGuard<'_, HashMap<String, Gates>> {
        self.gates
            .write()
            .unwrap_or_else(|error| error.into_inner())
    }
}

#[async_trait]
impl Store for MemoryStore {
    async fn gates(&self, flag: &str) -> Result<Gates, Error> {
        Ok(self.read().get(flag).cloned().unwrap_or_default())
    }

    async fn put(&self, flag: &str, gates: Gates) -> Result<(), Error> {
        self.write().insert(flag.to_owned(), gates);
        Ok(())
    }

    async fn remove(&self, flag: &str) -> Result<(), Error> {
        self.write().remove(flag);
        Ok(())
    }

    async fn flags(&self) -> Result<Vec<String>, Error> {
        Ok(self.read().keys().cloned().collect())
    }
}
