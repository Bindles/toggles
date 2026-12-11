use axum::body::Body;
use axum::http::{Request, StatusCode};
use axum::Router;
use http_body_util::BodyExt;
use serde_json::{json, Value};
use toggles::Toggles;
use toggles_admin::{Admin, Auth};
use tower::ServiceExt;

const TOKEN: &str = "s3cret";

fn app(toggles: Toggles) -> Router {
    Admin::new(toggles, Auth::Bearer(TOKEN.to_owned())).router()
}

async fn send(
    app: Router,
    method: &str,
    uri: &str,
    token: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut request = Request::builder().method(method).uri(uri);

    if let Some(token) = token {
        request = request.header("authorization", format!("Bearer {token}"));
    }

    let body = match body {
        Some(value) => Body::from(value.to_string()),
        None => Body::empty(),
    };

    let response = app
        .oneshot(request.body(body).unwrap())
        .await
        .expect("the router answers");

    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let value = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).unwrap_or(Value::Null)
    };

    (status, value)
}

#[tokio::test]
async fn list_shows_every_flag_with_its_gates() {
    let toggles = Toggles::default();
    toggles.enable("search").await.unwrap();
    toggles.enable_actor("beta", "user-1").await.unwrap();

    let (status, body) = send(app(toggles), "GET", "/toggles", Some(TOKEN), None).await;

    assert_eq!(status, StatusCode::OK);
    let flags = body["flags"].as_array().unwrap();
    assert_eq!(flags.len(), 2);
    assert_eq!(flags[0]["name"], "beta");
    assert_eq!(flags[0]["enabled"], false);
    assert_eq!(flags[1]["name"], "search");
    assert_eq!(flags[1]["enabled"], true);
}

#[tokio::test]
async fn show_returns_the_gates_of_one_flag() {
    let toggles = Toggles::default();
    toggles.enable_percentage("checkout", 10).await.unwrap();

    let (status, body) = send(app(toggles), "GET", "/toggles/checkout", Some(TOKEN), None).await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["name"], "checkout");
    assert_eq!(body["gates"]["percentage"], 10);
}

#[tokio::test]
async fn a_put_replaces_every_gate() {
    let toggles = Toggles::default();
    toggles.enable("search").await.unwrap();
    toggles.enable_actor("search", "user-old").await.unwrap();

    let (status, body) = send(
        app(toggles.clone()),
        "PUT",
        "/toggles/search",
        Some(TOKEN),
        Some(json!({ "boolean": false, "percentage": 50, "actors": ["user-1"] })),
    )
    .await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["gates"]["boolean"], false);
    assert_eq!(body["gates"]["percentage"], 50);
    assert_eq!(body["gates"]["actors"], json!(["user-1"]));

    let gates = toggles.gates("search").await.unwrap();
    assert_eq!(gates.boolean, Some(false));
    assert_eq!(gates.percentage, Some(50));
    assert!(gates.actors.contains("user-1"));
    assert!(!gates.actors.contains("user-old"));
    assert!(!toggles.enabled("search", None).await.unwrap());
}

#[tokio::test]
async fn a_put_without_fields_clears_the_gates() {
    let toggles = Toggles::default();
    toggles.enable("search").await.unwrap();

    let (status, body) = send(
        app(toggles.clone()),
        "PUT",
        "/toggles/search",
        Some(TOKEN),
        Some(json!({})),
    )
    .await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["gates"], json!({}));
    assert!(toggles.gates("search").await.unwrap().is_empty());
}

#[tokio::test]
async fn delete_removes_the_flag() {
    let toggles = Toggles::default();
    toggles.enable("search").await.unwrap();

    let (status, body) = send(
        app(toggles.clone()),
        "DELETE",
        "/toggles/search",
        Some(TOKEN),
        None,
    )
    .await;

    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(body, Value::Null);
    assert!(toggles.features().await.unwrap().is_empty());
}

#[tokio::test]
async fn a_missing_or_wrong_token_is_401() {
    let toggles = Toggles::default();
    toggles.enable("search").await.unwrap();

    let (status, body) = send(app(toggles.clone()), "GET", "/toggles", None, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body["error"], "unauthorized");

    let (status, _) = send(app(toggles.clone()), "GET", "/toggles", Some("wrong"), None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let (status, _) = send(app(toggles), "GET", "/toggles", Some(TOKEN), None).await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn a_percentage_above_a_hundred_is_422_and_changes_nothing() {
    let toggles = Toggles::default();
    toggles.enable_percentage("checkout", 10).await.unwrap();

    let (status, body) = send(
        app(toggles.clone()),
        "PUT",
        "/toggles/checkout",
        Some(TOKEN),
        Some(json!({ "percentage": 101 })),
    )
    .await;

    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["error"], "percentage must be from 0 to 100");
    assert_eq!(
        toggles.gates("checkout").await.unwrap().percentage,
        Some(10)
    );
}

#[tokio::test]
async fn a_negative_percentage_is_422() {
    let toggles = Toggles::default();
    toggles.enable("checkout").await.unwrap();

    let (status, _) = send(
        app(toggles),
        "PUT",
        "/toggles/checkout",
        Some(TOKEN),
        Some(json!({ "percentage": -1 })),
    )
    .await;

    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn an_unknown_flag_is_404() {
    let toggles = Toggles::default();

    let (status, body) = send(
        app(toggles.clone()),
        "GET",
        "/toggles/missing",
        Some(TOKEN),
        None,
    )
    .await;

    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["error"], "unknown flag");

    let (status, body) = send(
        app(toggles),
        "PUT",
        "/toggles/missing",
        Some(TOKEN),
        Some(json!({ "boolean": true })),
    )
    .await;

    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["error"], "unknown flag");
}

#[tokio::test]
async fn open_needs_no_token() {
    let toggles = Toggles::default();
    toggles.enable("search").await.unwrap();

    let app = Admin::new(toggles, Auth::Open).router();
    let (status, body) = send(app, "GET", "/toggles", None, None).await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["flags"][0]["name"], "search");
}

#[tokio::test]
async fn a_malformed_body_is_422() {
    let toggles = Toggles::default();
    toggles.enable("search").await.unwrap();

    let app = Admin::new(toggles, Auth::Bearer(TOKEN.to_owned())).router();
    let request = Request::builder()
        .method("PUT")
        .uri("/toggles/search")
        .header("authorization", format!("Bearer {TOKEN}"))
        .body(Body::from("not json"))
        .unwrap();

    let response = app.oneshot(request).await.unwrap();

    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn a_body_above_64_kib_is_refused() {
    let toggles = Toggles::default();
    toggles.enable("search").await.unwrap();

    let app = Admin::new(toggles, Auth::Bearer(TOKEN.to_owned())).router();
    let padding = "x".repeat(70 * 1024);
    let request = Request::builder()
        .method("PUT")
        .uri("/toggles/search")
        .header("authorization", format!("Bearer {TOKEN}"))
        .body(Body::from(json!({ "actors": [padding] }).to_string()))
        .unwrap();

    let response = app.oneshot(request).await.unwrap();

    assert_eq!(response.status(), StatusCode::PAYLOAD_TOO_LARGE);
}

#[tokio::test]
async fn a_bearer_token_is_not_echoed() {
    let toggles = Toggles::default();
    toggles.enable("search").await.unwrap();

    let app = Admin::new(toggles, Auth::Bearer(TOKEN.to_owned())).router();
    let request = Request::builder()
        .method("GET")
        .uri("/toggles")
        .header("authorization", format!("Bearer {TOKEN}"))
        .body(Body::empty())
        .unwrap();

    let response = app.oneshot(request).await.unwrap();
    let body = response.into_body().collect().await.unwrap().to_bytes();

    assert!(!String::from_utf8_lossy(&body).contains(TOKEN));
}
