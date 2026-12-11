use std::collections::HashMap;
use std::sync::{RwLock, RwLockReadGuard, RwLockWriteGuard};
use std::time::{Duration, Instant};

use async_trait::async_trait;

use crate::{Error, Gates, Store};

/// One cached answer, with the moment it was read.
struct Entry {
    gates: Gates,
    stored_at: Instant,
}

/// A store that remembers the gates it read for a short time.
///
/// Reads within the TTL answer from memory. A write or a remove goes to the
/// inner store and drops the cached answer for that flag, so a local change is
/// visible on the next read. There is no background task: an expired entry is
/// replaced on the read that finds it.
///
/// [`Cached::new`] uses a 30 second TTL. [`Cached::with_ttl`] takes another
/// value, and a zero TTL turns caching off.
pub struct Cached<S> {
    inner: S,
    ttl: Duration,
    entries: RwLock<HashMap<String, Entry>>,
}

impl<S> Cached<S> {
    /// Wrap `inner` and cache reads for 30 seconds.
    pub fn new(inner: S) -> Self {
        Self::with_ttl(inner, Duration::from_secs(30))
    }

    /// Wrap `inner` and cache reads for `ttl`. A zero TTL turns caching off.
    pub fn with_ttl(inner: S, ttl: Duration) -> Self {
        Self {
            inner,
            ttl,
            entries: RwLock::new(HashMap::new()),
        }
    }

    fn read(&self) -> RwLockReadGuard<'_, HashMap<String, Entry>> {
        self.entries
            .read()
            .unwrap_or_else(|error| error.into_inner())
    }

    fn write(&self) -> RwLockWriteGuard<'_, HashMap<String, Entry>> {
        self.entries
            .write()
            .unwrap_or_else(|error| error.into_inner())
    }
}

#[async_trait]
impl<S: Store> Store for Cached<S> {
    async fn gates(&self, flag: &str) -> Result<Gates, Error> {
        if self.ttl.is_zero() {
            return self.inner.gates(flag).await;
        }

        let fresh = {
            let entries = self.read();
            entries
                .get(flag)
                .filter(|entry| entry.stored_at.elapsed() < self.ttl)
                .map(|entry| entry.gates.clone())
        };

        if let Some(gates) = fresh {
            return Ok(gates);
        }

        let gates = self.inner.gates(flag).await?;
        self.write().insert(
            flag.to_owned(),
            Entry {
                gates: gates.clone(),
                stored_at: Instant::now(),
            },
        );
        Ok(gates)
    }

    async fn put(&self, flag: &str, gates: Gates) -> Result<(), Error> {
        self.inner.put(flag, gates).await?;
        self.write().remove(flag);
        Ok(())
    }

    async fn remove(&self, flag: &str) -> Result<(), Error> {
        self.inner.remove(flag).await?;
        self.write().remove(flag);
        Ok(())
    }

    async fn flags(&self) -> Result<Vec<String>, Error> {
        self.inner.flags().await
    }
}
