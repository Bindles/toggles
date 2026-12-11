#![cfg(feature = "postgres")]

use toggles::{Gates, Store};
use toggles_sqlx::SqlStore;

#[tokio::test]
async fn a_round_trip_on_postgres() {
    let Ok(url) = std::env::var("TOGGLES_TEST_POSTGRES") else {
        println!("skipped: TOGGLES_TEST_POSTGRES is not set");
        return;
    };

    let store = SqlStore::connect(&url).await.unwrap();
    store.migrate().await.unwrap();

    let flag = format!(
        "test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    );

    let gates = Gates {
        boolean: Some(true),
        actors: ["user-1".to_owned()].into(),
        percentage: Some(10),
    };

    store.put(&flag, gates.clone()).await.unwrap();
    assert_eq!(store.gates(&flag).await.unwrap(), gates);
    assert!(store.flags().await.unwrap().contains(&flag));

    store.remove(&flag).await.unwrap();
    assert!(store.gates(&flag).await.unwrap().is_empty());
    assert!(!store.flags().await.unwrap().contains(&flag));
}
