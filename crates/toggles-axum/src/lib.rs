//! axum middleware for [`toggles`].
//!
//! ```
//! use axum::{middleware, routing::get, Router};
//! use toggles::Toggles;
//! use toggles_axum::{require_flag, RequireFlag};
//!
//! # async fn beta() -> &'static str { "beta" }
//! # #[tokio::main]
//! # async fn main() {
//! let toggles = Toggles::default();
//! let app: Router = Router::new()
//!     .route("/beta", get(beta))
//!     .route_layer(middleware::from_fn_with_state(
//!         RequireFlag::new(toggles, "beta"),
//!         require_flag,
//!     ));
//! # let _ = app;
//! # }
//! ```
//!
//! A request for a route whose flag is off gets `404 Not Found`, so a hidden
//! page looks like it does not exist. A failing store gets `500`.
//!
//! The actor id comes from the `x-toggle-actor` header by default. Set
//! another header with [`RequireFlag::actor_header`].

use std::sync::Arc;

use axum::extract::{Request, State};
use axum::http::{HeaderName, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use toggles::{Store, Toggles};

/// Which flag [`require_flag`] checks, and where the actor id comes from.
#[derive(Clone)]
pub struct RequireFlag<S> {
    toggles: Toggles<S>,
    flag: Arc<str>,
    actor_header: HeaderName,
}

impl<S> RequireFlag<S> {
    /// Check `flag` for every request that reaches this layer.
    pub fn new(toggles: Toggles<S>, flag: impl Into<Arc<str>>) -> Self {
        Self {
            toggles,
            flag: flag.into(),
            actor_header: HeaderName::from_static("x-toggle-actor"),
        }
    }

    /// Read the actor id from `header` instead of `x-toggle-actor`.
    pub fn actor_header(mut self, header: HeaderName) -> Self {
        self.actor_header = header;
        self
    }
}

/// Let the request through when the flag is on, and answer `404` when it is
/// off.
///
/// Add it to a route or a whole router with
/// [`axum::middleware::from_fn_with_state`]:
///
/// ```ignore
/// .route_layer(middleware::from_fn_with_state(
///     RequireFlag::new(toggles, "beta"),
///     require_flag,
/// ))
/// ```
pub async fn require_flag<S>(
    State(config): State<RequireFlag<S>>,
    request: Request,
    next: Next,
) -> Response
where
    S: Store + Clone + Send + Sync + 'static,
{
    let actor = request
        .headers()
        .get(&config.actor_header)
        .and_then(|value| value.to_str().ok());

    match config.toggles.enabled(&config.flag, actor).await {
        Ok(true) => next.run(request).await,
        Ok(false) => StatusCode::NOT_FOUND.into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::Request as HttpRequest;
    use axum::routing::get;
    use axum::Router;
    use tower::ServiceExt;

    async fn beta() -> &'static str {
        "beta"
    }

    fn app(toggles: Toggles) -> Router {
        Router::new()
            .route("/beta", get(beta))
            .route_layer(axum::middleware::from_fn_with_state(
                RequireFlag::new(toggles, "beta"),
                require_flag,
            ))
    }

    async fn status(app: Router, actor: Option<&str>) -> StatusCode {
        let mut request = HttpRequest::get("/beta");
        if let Some(actor) = actor {
            request = request.header("x-toggle-actor", actor);
        }

        app.oneshot(request.body(Body::empty()).unwrap())
            .await
            .unwrap()
            .status()
    }

    #[tokio::test]
    async fn a_disabled_flag_hides_the_route() {
        assert_eq!(
            status(app(Toggles::default()), None).await,
            StatusCode::NOT_FOUND
        );
    }

    #[tokio::test]
    async fn an_enabled_flag_serves_the_route() {
        let toggles = Toggles::default();
        toggles.enable("beta").await.unwrap();

        assert_eq!(status(app(toggles), None).await, StatusCode::OK);
    }

    #[tokio::test]
    async fn an_actor_gate_reads_the_header() {
        let toggles = Toggles::default();
        toggles.enable_actor("beta", "user-1").await.unwrap();

        assert_eq!(
            status(app(toggles.clone()), Some("user-1")).await,
            StatusCode::OK
        );
        assert_eq!(
            status(app(toggles), Some("user-2")).await,
            StatusCode::NOT_FOUND
        );
    }

    #[tokio::test]
    async fn a_custom_actor_header_is_read() {
        let toggles = Toggles::default();
        toggles.enable_actor("beta", "user-1").await.unwrap();

        let app = Router::new().route("/beta", get(beta)).route_layer(
            axum::middleware::from_fn_with_state(
                RequireFlag::new(toggles, "beta")
                    .actor_header(HeaderName::from_static("x-user-id")),
                require_flag,
            ),
        );

        let request = HttpRequest::get("/beta")
            .header("x-user-id", "user-1")
            .body(Body::empty())
            .unwrap();

        assert_eq!(app.oneshot(request).await.unwrap().status(), StatusCode::OK);
    }
}
