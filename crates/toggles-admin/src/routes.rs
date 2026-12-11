use std::sync::Arc;

use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{middleware, Json, Router};
use serde::{Deserialize, Serialize};
use toggles::{Gates, Store, Toggles};

use crate::auth::require_token;
use crate::Admin;

/// A JSON admin body is tiny; anything near this is a mistake or an attack.
const MAX_BODY: usize = 64 * 1024;

pub(crate) fn router<S: Store + 'static>(admin: Admin<S>) -> Router {
    let state = Arc::new(admin);

    Router::new()
        .route("/toggles", get(list::<S>))
        .route(
            "/toggles/{flag}",
            get(show::<S>).put(replace::<S>).delete(remove::<S>),
        )
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            require_token::<S>,
        ))
        .layer(DefaultBodyLimit::max(MAX_BODY))
        .with_state(state)
}

#[derive(Serialize)]
struct FlagList {
    flags: Vec<FlagSummary>,
}

#[derive(Serialize)]
struct FlagSummary {
    name: String,
    enabled: bool,
    gates: Gates,
}

#[derive(Serialize)]
struct FlagDetail {
    name: String,
    gates: Gates,
}

/// A replacement for every gate of one flag. Missing fields mean `null` or an
/// empty list, so a `PUT` always replaces the whole gate set.
#[derive(Deserialize)]
struct PutBody {
    #[serde(default)]
    boolean: Option<bool>,
    #[serde(default)]
    percentage: Option<i64>,
    #[serde(default)]
    actors: Vec<String>,
}

/// A failed admin call, with a JSON body the caller can read.
struct ApiError {
    status: StatusCode,
    message: &'static str,
}

impl ApiError {
    fn store(error: toggles::Error) -> Self {
        tracing::error!(%error, "toggles-admin: flag store failed");

        Self {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            message: "store error",
        }
    }

    fn unknown() -> Self {
        Self {
            status: StatusCode::NOT_FOUND,
            message: "unknown flag",
        }
    }

    fn bad_body() -> Self {
        Self {
            status: StatusCode::UNPROCESSABLE_ENTITY,
            message: "invalid body",
        }
    }

    fn percentage() -> Self {
        Self {
            status: StatusCode::UNPROCESSABLE_ENTITY,
            message: "percentage must be from 0 to 100",
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (
            self.status,
            Json(serde_json::json!({ "error": self.message })),
        )
            .into_response()
    }
}

async fn list<S: Store + 'static>(
    State(admin): State<Arc<Admin<S>>>,
) -> Result<Json<FlagList>, ApiError> {
    let mut flags = Vec::new();

    for name in admin.toggles.features().await.map_err(ApiError::store)? {
        let gates = admin.toggles.gates(&name).await.map_err(ApiError::store)?;
        let enabled = gates.enabled(&name, None);
        flags.push(FlagSummary {
            name,
            enabled,
            gates,
        });
    }

    Ok(Json(FlagList { flags }))
}

async fn show<S: Store + 'static>(
    State(admin): State<Arc<Admin<S>>>,
    Path(flag): Path<String>,
) -> Result<Json<FlagDetail>, ApiError> {
    let gates = gates_of(&admin.toggles, &flag).await?;
    Ok(Json(FlagDetail { name: flag, gates }))
}

async fn replace<S: Store + 'static>(
    State(admin): State<Arc<Admin<S>>>,
    Path(flag): Path<String>,
    body: Bytes,
) -> Result<Json<FlagDetail>, ApiError> {
    // The flag must exist: `PUT` replaces gates, it never invents a flag.
    gates_of(&admin.toggles, &flag).await?;

    let body: PutBody = serde_json::from_slice(&body).map_err(|_| ApiError::bad_body())?;

    let percentage = match body.percentage {
        Some(value) => match u8::try_from(value) {
            Ok(value) if value <= 100 => Some(value),
            _ => return Err(ApiError::percentage()),
        },
        None => None,
    };

    let gates = Gates {
        boolean: body.boolean,
        actors: body.actors.into_iter().collect(),
        percentage,
    };

    // An empty gate set means "no flag" in the core, so remove instead of
    // writing a row that every read would treat as unknown.
    if gates.is_empty() {
        admin.toggles.remove(&flag).await.map_err(ApiError::store)?;
    } else {
        admin
            .toggles
            .store()
            .put(&flag, gates)
            .await
            .map_err(ApiError::store)?;
    }

    let gates = admin.toggles.gates(&flag).await.map_err(ApiError::store)?;
    Ok(Json(FlagDetail { name: flag, gates }))
}

async fn remove<S: Store + 'static>(
    State(admin): State<Arc<Admin<S>>>,
    Path(flag): Path<String>,
) -> Result<StatusCode, ApiError> {
    admin.toggles.remove(&flag).await.map_err(ApiError::store)?;
    Ok(StatusCode::NO_CONTENT)
}

/// The gates of a flag that exists. An unknown flag is a `404`, not an empty
/// gate set, because the core cannot tell the two apart on its own.
async fn gates_of<S: Store>(toggles: &Toggles<S>, flag: &str) -> Result<Gates, ApiError> {
    let known = toggles
        .features()
        .await
        .map_err(ApiError::store)?
        .iter()
        .any(|name| name == flag);

    if !known {
        return Err(ApiError::unknown());
    }

    toggles.gates(flag).await.map_err(ApiError::store)
}
