//! A small axum app that shows the `toggles` crates together.
//!
//! `/` is always on. `/beta` is behind the `beta` flag, so it answers `404`
//! until the flag is enabled. The JSON admin API is mounted at `/toggles`.

use axum::response::Html;
use axum::routing::get;
use axum::{middleware, Router};
use toggles::Toggles;
use toggles_admin::{Admin, Auth};
use toggles_axum::{require_flag, RequireFlag};

/// The bearer token the demo admin API expects.
pub const ADMIN_TOKEN: &str = "demo-token";

/// The flags of the demo. `beta` exists but is off for anonymous visitors, so
/// the admin `PUT` has a flag to replace.
pub async fn flags() -> Toggles {
    let flags = Toggles::default();
    flags
        .enable_actor("beta", "demo-user")
        .await
        .expect("the memory store cannot fail");
    flags
}

/// Build the demo app around `toggles`.
///
/// The flag layer covers `/beta` only. The admin router stays reachable while
/// the flag is off, or the flag could never be turned on.
pub fn app(toggles: Toggles) -> Router {
    let beta = Router::new()
        .route("/beta", get(beta))
        .route_layer(middleware::from_fn_with_state(
            RequireFlag::new(toggles.clone(), "beta"),
            require_flag,
        ));

    Router::new()
        .route("/", get(index))
        .merge(beta)
        .merge(Admin::new(toggles, Auth::Bearer(ADMIN_TOKEN.to_owned())).router())
}

async fn index() -> Html<&'static str> {
    Html(INDEX)
}

async fn beta() -> Html<&'static str> {
    Html(BETA)
}

const INDEX: &str = r#"<!doctype html>
<html lang="en">
  <head>
    <meta charset="utf-8">
    <title>toggles demo</title>
  </head>
  <body>
    <h1>toggles demo</h1>
    <p><a href="/beta">/beta</a> sits behind the <code>beta</code> flag. It
    answers 404 while the flag is off.</p>
    <p>Turn it on, then reload:</p>
    <pre>curl -X PUT http://127.0.0.1:3000/toggles/beta \
  -H 'authorization: Bearer demo-token' \
  -H 'content-type: application/json' \
  -d '{"boolean":true}'</pre>
    <p>Turn it off again:</p>
    <pre>curl -X DELETE http://127.0.0.1:3000/toggles/beta \
  -H 'authorization: Bearer demo-token'</pre>
    <p>The admin API lists the flags at <a href="/toggles">/toggles</a>. It
    needs the token above.</p>
  </body>
</html>
"#;

const BETA: &str = r#"<!doctype html>
<html lang="en">
  <head><meta charset="utf-8"><title>beta</title></head>
  <body>
    <h1>The beta page</h1>
    <p>You can see this page because the <code>beta</code> flag is on.</p>
    <p><a href="/">Back</a></p>
  </body>
</html>
"#;
