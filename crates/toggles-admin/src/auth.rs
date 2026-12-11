use std::sync::Arc;

use axum::extract::{Request, State};
use axum::http::{header, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use subtle::ConstantTimeEq;

use crate::Admin;

/// Who may call the admin API.
#[derive(Clone, Debug)]
pub enum Auth {
    /// Require `Authorization: Bearer <token>`.
    Bearer(String),
    /// No check, chosen on purpose. Constructing an admin with this variant
    /// logs one warning.
    Open,
}

/// Let a request through when it carries the bearer token, or when the host
/// chose [`Auth::Open`].
pub(crate) async fn require_token<S>(
    State(admin): State<Arc<Admin<S>>>,
    request: Request,
    next: Next,
) -> Response
where
    S: toggles::Store + 'static,
{
    let allowed = match &admin.auth {
        Auth::Open => true,
        Auth::Bearer(token) => {
            let expected = format!("Bearer {token}");
            request
                .headers()
                .get(header::AUTHORIZATION)
                .and_then(|value| value.to_str().ok())
                .is_some_and(|value| bool::from(value.as_bytes().ct_eq(expected.as_bytes())))
        }
    };

    if allowed {
        next.run(request).await
    } else {
        (
            StatusCode::UNAUTHORIZED,
            [(header::WWW_AUTHENTICATE, "Bearer")],
            axum::Json(serde_json::json!({ "error": "unauthorized" })),
        )
            .into_response()
    }
}
