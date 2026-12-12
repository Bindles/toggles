use axum::body::Body;
use axum::http::{Request, StatusCode};
use axum::Router;
use axum_demo::{app, flags};
use http_body_util::BodyExt;
use toggles::Toggles;
use tower::ServiceExt;

async fn get(app: Router, path: &str) -> (StatusCode, String) {
    let response = app
        .oneshot(Request::get(path).body(Body::empty()).unwrap())
        .await
        .unwrap();

    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();

    (status, String::from_utf8_lossy(&bytes).into_owned())
}

#[tokio::test]
async fn the_beta_page_is_hidden_until_the_flag_is_on() {
    let toggles: Toggles = flags().await;

    assert_eq!(
        get(app(toggles.clone()), "/beta").await.0,
        StatusCode::NOT_FOUND
    );

    toggles.enable("beta").await.unwrap();

    let (status, body) = get(app(toggles), "/beta").await;
    assert_eq!(status, StatusCode::OK);
    assert!(body.contains("beta"));
}

#[tokio::test]
async fn the_index_page_explains_the_demo() {
    let (status, body) = get(app(flags().await), "/").await;

    assert_eq!(status, StatusCode::OK);
    assert!(body.contains("/beta"));
    assert!(body.contains("demo-token"));
}
