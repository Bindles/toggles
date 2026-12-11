#![cfg(feature = "sqlite")]

use tempfile::TempDir;
use toggles::{Error, Gates, Store, Toggles};
use toggles_sqlx::SqlStore;

async fn store() -> (TempDir, SqlStore) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("flags.db");
    // `sqlite://C:/...` reads `C:` as a URL host and loses the drive letter,
    // so a Windows path goes after `sqlite:` with no slashes.
    let url = format!(
        "sqlite:{}?mode=rwc",
        path.display().to_string().replace('\\', "/")
    );

    let store = SqlStore::connect(&url).await.unwrap();
    store.migrate().await.unwrap();

    (dir, store)
}

fn gates(boolean: Option<bool>, actors: &[&str], percentage: Option<u8>) -> Gates {
    Gates {
        boolean,
        actors: actors.iter().map(|actor| (*actor).to_owned()).collect(),
        percentage,
    }
}

#[tokio::test]
async fn a_round_trip_keeps_every_gate() {
    let (_dir, store) = store().await;
    let gates = gates(Some(true), &["user-1", "user-2"], Some(25));

    store.put("search", gates.clone()).await.unwrap();

    assert_eq!(store.gates("search").await.unwrap(), gates);
}

#[tokio::test]
async fn put_replaces_the_actor_set() {
    let (_dir, store) = store().await;

    store
        .put("search", gates(None, &["user-1", "user-2"], None))
        .await
        .unwrap();
    store
        .put("search", gates(None, &["user-3"], None))
        .await
        .unwrap();

    let gates = store.gates("search").await.unwrap();
    assert_eq!(gates.actors, ["user-3".to_owned()].into_iter().collect());
}

#[tokio::test]
async fn a_percentage_above_a_hundred_is_refused() {
    let (_dir, store) = store().await;

    let result = store.put("search", gates(None, &[], Some(101))).await;

    assert!(matches!(result, Err(Error::Store(_))), "{result:?}");
}

#[tokio::test]
async fn remove_deletes_the_flag_and_its_actors() {
    let (_dir, store) = store().await;
    store
        .put("search", gates(Some(true), &["user-1"], Some(10)))
        .await
        .unwrap();

    store.remove("search").await.unwrap();

    assert!(store.gates("search").await.unwrap().is_empty());
    assert!(store.flags().await.unwrap().is_empty());
}

#[tokio::test]
async fn removing_an_unknown_flag_is_not_an_error() {
    let (_dir, store) = store().await;

    store.remove("never-existed").await.unwrap();
}

#[tokio::test]
async fn an_unknown_flag_has_no_gates() {
    let (_dir, store) = store().await;

    assert!(store.gates("missing").await.unwrap().is_empty());
    assert!(store.flags().await.unwrap().is_empty());
}

#[tokio::test]
async fn flags_come_back_sorted() {
    let (_dir, store) = store().await;
    store
        .put("beta", gates(Some(true), &[], None))
        .await
        .unwrap();
    store
        .put("alpha", gates(Some(true), &[], None))
        .await
        .unwrap();
    store
        .put("gamma", gates(Some(true), &[], None))
        .await
        .unwrap();

    assert_eq!(store.flags().await.unwrap(), ["alpha", "beta", "gamma"]);
}

#[tokio::test]
async fn a_second_put_with_the_same_actors_is_fine() {
    let (_dir, store) = store().await;
    let gates = gates(Some(true), &["user-1", "user-2"], None);

    store.put("search", gates.clone()).await.unwrap();
    store.put("search", gates.clone()).await.unwrap();

    assert_eq!(store.gates("search").await.unwrap(), gates);
}

#[tokio::test]
async fn another_scheme_is_refused_before_connecting() {
    let error = SqlStore::connect("mysql://localhost/flags").await;

    assert!(matches!(error, Err(Error::Store(_))));
}

#[tokio::test]
async fn toggles_works_over_the_store() {
    let (_dir, store) = store().await;
    let toggles = Toggles::new(store);

    toggles.enable_actor("beta", "user-1").await.unwrap();
    toggles.enable_percentage("checkout", 10).await.unwrap();

    assert!(toggles.enabled("beta", Some("user-1")).await.unwrap());
    assert!(!toggles.enabled("beta", Some("user-2")).await.unwrap());
    assert_eq!(
        toggles.features().await.unwrap(),
        ["beta".to_owned(), "checkout".to_owned()]
    );
}
