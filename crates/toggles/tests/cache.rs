use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use toggles::{Cached, Error, Gates, Store, Toggles};

/// A store that counts reads and keeps its gates in a map.
#[derive(Clone, Default)]
struct Spy {
    gates: Arc<Mutex<HashMap<String, Gates>>>,
    reads: Arc<AtomicUsize>,
}

impl Spy {
    fn with(flag: &str, gates: Gates) -> Self {
        let spy = Self::default();
        spy.gates.lock().unwrap().insert(flag.to_owned(), gates);
        spy
    }

    fn reads(&self) -> usize {
        self.reads.load(Ordering::SeqCst)
    }

    fn stored(&self, flag: &str) -> Option<Gates> {
        self.gates.lock().unwrap().get(flag).cloned()
    }
}

#[async_trait]
impl Store for Spy {
    async fn gates(&self, flag: &str) -> Result<Gates, Error> {
        self.reads.fetch_add(1, Ordering::SeqCst);
        Ok(self.stored(flag).unwrap_or_default())
    }

    async fn put(&self, flag: &str, gates: Gates) -> Result<(), Error> {
        self.gates.lock().unwrap().insert(flag.to_owned(), gates);
        Ok(())
    }

    async fn remove(&self, flag: &str) -> Result<(), Error> {
        self.gates.lock().unwrap().remove(flag);
        Ok(())
    }

    async fn flags(&self) -> Result<Vec<String>, Error> {
        Ok(self.gates.lock().unwrap().keys().cloned().collect())
    }
}

#[tokio::test]
async fn a_fresh_entry_does_not_hit_the_inner_store() {
    let spy = Spy::with(
        "beta",
        Gates {
            boolean: Some(true),
            ..Gates::default()
        },
    );
    let toggles = Toggles::new(Cached::new(spy.clone()));

    assert!(toggles.enabled("beta", None).await.unwrap());
    assert!(toggles.enabled("beta", None).await.unwrap());
    assert!(toggles.enabled("beta", Some("user-1")).await.unwrap());

    assert_eq!(spy.reads(), 1);
}

#[tokio::test]
async fn an_expired_entry_forwards_to_the_inner_store() {
    let spy = Spy::with("beta", Gates::default());
    let store = Cached::with_ttl(spy.clone(), Duration::from_millis(1));

    store.gates("beta").await.unwrap();
    std::thread::sleep(Duration::from_millis(20));
    store.gates("beta").await.unwrap();

    assert_eq!(spy.reads(), 2);
}

#[tokio::test]
async fn a_put_drops_the_cached_answer() {
    let spy = Spy::with("beta", Gates::default());
    let store = Cached::with_ttl(spy.clone(), Duration::from_secs(60));

    store.gates("beta").await.unwrap();
    store
        .put(
            "beta",
            Gates {
                boolean: Some(true),
                ..Gates::default()
            },
        )
        .await
        .unwrap();

    let gates = store.gates("beta").await.unwrap();
    assert_eq!(gates.boolean, Some(true));
    assert_eq!(spy.reads(), 2);
}

#[tokio::test]
async fn a_remove_drops_the_cached_answer() {
    let spy = Spy::with(
        "beta",
        Gates {
            boolean: Some(true),
            ..Gates::default()
        },
    );
    let store = Cached::with_ttl(spy.clone(), Duration::from_secs(60));

    store.gates("beta").await.unwrap();
    store.remove("beta").await.unwrap();

    assert!(store.gates("beta").await.unwrap().is_empty());
    assert_eq!(spy.reads(), 2);
}

#[tokio::test]
async fn a_zero_ttl_always_forwards() {
    let spy = Spy::with(
        "beta",
        Gates {
            boolean: Some(true),
            ..Gates::default()
        },
    );
    let store = Cached::with_ttl(spy.clone(), Duration::ZERO);

    assert_eq!(store.gates("beta").await.unwrap().boolean, Some(true));
    assert_eq!(store.gates("beta").await.unwrap().boolean, Some(true));

    assert_eq!(spy.reads(), 2);
}
